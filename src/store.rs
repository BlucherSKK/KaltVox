// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// This file is part of KaltVox.
//
// KaltVox is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// KaltVox is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with KaltVox. If not, see <https://www.gnu.org/licenses/>.

//! Embedded pure-Rust library cache backed by `redb` with content-addressed cover deduplication.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use redb::{Database, Durability, ReadableDatabase, ReadableTable, TableDefinition};

use crate::library::{self, Library, Playlist, Track};

pub const SCHEMA_VERSION: i64 = 3;
/// Bump when cover or tag extraction changes so cached `Missing` thumbs are queued again.
pub const TAG_PARSER_VERSION: i64 = 2;
const RECORD_VERSION: u8 = 1;

const META: TableDefinition<&str, &str> = TableDefinition::new("meta");
const TRACKS: TableDefinition<&str, &[u8]> = TableDefinition::new("tracks");
const COVERS: TableDefinition<[u8; 24], &[u8]> = TableDefinition::new("covers");
const PLAYLISTS: TableDefinition<&str, &[u8]> = TableDefinition::new("playlists");

pub type CoverHash = [u8; 24];

#[derive(Clone)]
pub struct Store {
    db: Arc<Database>,
}

#[derive(Clone)]
pub struct TrackStamp {
    pub size: u64,
    pub mtime_ns: i64,
    pub tag_parser_version: i64,
}

#[derive(Clone)]
pub struct PlaylistDraft {
    pub path: PathBuf,
    pub name: String,
    pub track_paths: Vec<PathBuf>,
}

#[derive(Clone, Default)]
pub struct LibraryPatch {
    pub added: Vec<Track>,
    pub updated: Vec<Track>,
    pub removed: Vec<PathBuf>,
    pub playlists: Option<Vec<PlaylistDraft>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThumbState {
    Pending,
    Missing,
    Ready(Vec<u8>),
}

#[derive(Clone, Debug)]
pub enum ThumbBatchItem {
    Pending,
    Missing,
    Ready(CoverHash, Arc<[u8]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThumbRef {
    Pending,
    Missing,
    Ready(CoverHash),
}

struct TrackRecord {
    size: u64,
    mtime_ns: i64,
    tag_parser_version: i64,
    duration_ms: u64,
    bitrate: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u8>,
    title: String,
    artist: String,
    album: String,
    thumb: ThumbRef,
}

pub enum SyncEvent {
    Patch(LibraryPatch),
    Progress(usize, usize),
    /// Tag diff is in memory; carries paths whose thumbnail state is `Pending`.
    Ready(Vec<PathBuf>),
    Done,
}

pub enum ThumbCommand {
    /// Currently visible / playing tracks — jump to the front of the urgent queue in order.
    Prioritize(Vec<PathBuf>),
    /// Background backlog of tracks with `Pending` thumbnails.
    Backfill(Vec<PathBuf>),
    /// Invalidate modified tracks so they can be re-extracted.
    Invalidate(Vec<PathBuf>),
}

pub struct ThumbEvent {
    pub path: String,
    pub hash: Option<CoverHash>,
    pub jpeg: Option<Arc<[u8]>>,
}

pub fn cover_fingerprint(bytes: &[u8]) -> CoverHash {
    let (len, h1, h2) = library::bytes_fingerprint(bytes);
    let mut out = [0u8; 24];
    out[0..8].copy_from_slice(&(len as u64).to_le_bytes());
    out[8..16].copy_from_slice(&h1.to_le_bytes());
    out[16..24].copy_from_slice(&h2.to_le_bytes());
    out
}

fn push_opt_u32(out: &mut Vec<u8>, value: Option<u32>) {
    match value {
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&v.to_le_bytes());
        }
        None => out.push(0),
    }
}

fn push_opt_u8(out: &mut Vec<u8>, value: Option<u8>) {
    match value {
        Some(v) => {
            out.push(1);
            out.push(v);
        }
        None => out.push(0),
    }
}

fn push_str(out: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn read_u8(buf: &[u8], pos: &mut usize) -> Option<u8> {
    let b = *buf.get(*pos)?;
    *pos += 1;
    Some(b)
}

fn read_u32(buf: &[u8], pos: &mut usize) -> Option<u32> {
    let slice = buf.get(*pos..*pos + 4)?;
    *pos += 4;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}

fn read_u64(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let slice = buf.get(*pos..*pos + 8)?;
    *pos += 8;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}

fn read_i64(buf: &[u8], pos: &mut usize) -> Option<i64> {
    let slice = buf.get(*pos..*pos + 8)?;
    *pos += 8;
    Some(i64::from_le_bytes(slice.try_into().ok()?))
}

fn read_opt_u32(buf: &[u8], pos: &mut usize) -> Option<Option<u32>> {
    match read_u8(buf, pos)? {
        0 => Some(None),
        1 => Some(Some(read_u32(buf, pos)?)),
        _ => None,
    }
}

fn read_opt_u8(buf: &[u8], pos: &mut usize) -> Option<Option<u8>> {
    match read_u8(buf, pos)? {
        0 => Some(None),
        1 => Some(Some(read_u8(buf, pos)?)),
        _ => None,
    }
}

fn read_str(buf: &[u8], pos: &mut usize) -> Option<String> {
    let len = read_u32(buf, pos)? as usize;
    let slice = buf.get(*pos..*pos + len)?;
    *pos += len;
    String::from_utf8(slice.to_vec()).ok()
}

fn encode_track(rec: &TrackRecord) -> Vec<u8> {
    let mut out =
        Vec::with_capacity(64 + rec.title.len() + rec.artist.len() + rec.album.len() + 25);
    out.push(RECORD_VERSION);
    out.extend_from_slice(&rec.size.to_le_bytes());
    out.extend_from_slice(&rec.mtime_ns.to_le_bytes());
    out.extend_from_slice(&rec.tag_parser_version.to_le_bytes());
    out.extend_from_slice(&rec.duration_ms.to_le_bytes());
    push_opt_u32(&mut out, rec.bitrate);
    push_opt_u32(&mut out, rec.sample_rate);
    push_opt_u8(&mut out, rec.channels);
    push_str(&mut out, &rec.title);
    push_str(&mut out, &rec.artist);
    push_str(&mut out, &rec.album);
    match rec.thumb {
        ThumbRef::Pending => out.push(0),
        ThumbRef::Missing => out.push(1),
        ThumbRef::Ready(hash) => {
            out.push(2);
            out.extend_from_slice(&hash);
        }
    }
    out
}

fn decode_track(buf: &[u8]) -> Option<TrackRecord> {
    let mut pos = 0;
    if read_u8(buf, &mut pos)? != RECORD_VERSION {
        return None;
    }
    let size = read_u64(buf, &mut pos)?;
    let mtime_ns = read_i64(buf, &mut pos)?;
    let tag_parser_version = read_i64(buf, &mut pos)?;
    let duration_ms = read_u64(buf, &mut pos)?;
    let bitrate = read_opt_u32(buf, &mut pos)?;
    let sample_rate = read_opt_u32(buf, &mut pos)?;
    let channels = read_opt_u8(buf, &mut pos)?;
    let title = read_str(buf, &mut pos)?;
    let artist = read_str(buf, &mut pos)?;
    let album = read_str(buf, &mut pos)?;
    let thumb = match read_u8(buf, &mut pos)? {
        0 => ThumbRef::Pending,
        1 => ThumbRef::Missing,
        2 => {
            let slice = buf.get(pos..pos + 24)?;
            let hash: CoverHash = slice.try_into().ok()?;
            ThumbRef::Ready(hash)
        }
        _ => return None,
    };
    Some(TrackRecord {
        size,
        mtime_ns,
        tag_parser_version,
        duration_ms,
        bitrate,
        sample_rate,
        channels,
        title,
        artist,
        album,
        thumb,
    })
}

fn encode_playlist(name: &str, track_paths: &[String]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + name.len() + track_paths.len() * 32);
    out.push(RECORD_VERSION);
    push_str(&mut out, name);
    out.extend_from_slice(&(track_paths.len() as u32).to_le_bytes());
    for p in track_paths {
        push_str(&mut out, p);
    }
    out
}

fn decode_playlist(buf: &[u8]) -> Option<(String, Vec<String>)> {
    let mut pos = 0;
    if read_u8(buf, &mut pos)? != RECORD_VERSION {
        return None;
    }
    let name = read_str(buf, &mut pos)?;
    let count = read_u32(buf, &mut pos)? as usize;
    let mut paths = Vec::with_capacity(count);
    for _ in 0..count {
        paths.push(read_str(buf, &mut pos)?);
    }
    Some((name, paths))
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        let db = Database::create(path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        let store = Self {
            db: Arc::new(db),
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb write: {e}"))?;
        {
            let mut meta = tx.open_table(META).map_err(|e| format!("redb meta: {e}"))?;
            let _ = tx.open_table(TRACKS).map_err(|e| format!("redb tracks: {e}"))?;
            let _ = tx.open_table(COVERS).map_err(|e| format!("redb covers: {e}"))?;
            let _ = tx.open_table(PLAYLISTS).map_err(|e| format!("redb playlists: {e}"))?;
            let version = meta
                .get("schema_version")
                .map_err(|e| format!("redb meta: {e}"))?
                .and_then(|v| v.value().parse::<i64>().ok())
                .unwrap_or(0);
            if version > SCHEMA_VERSION {
                return Err(format!("library database schema {version} is newer than this player"));
            }
            if version < SCHEMA_VERSION {
                let ver_str = SCHEMA_VERSION.to_string();
                meta.insert("schema_version", ver_str.as_str())
                    .map_err(|e| format!("redb meta: {e}"))?;
            }
            if meta.get("tag_parser_version").map_err(|e| format!("redb meta: {e}"))?.is_none() {
                let tpv = TAG_PARSER_VERSION.to_string();
                meta.insert("tag_parser_version", tpv.as_str())
                    .map_err(|e| format!("redb meta: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb commit: {e}"))
    }

    pub fn tag_parser_version(&self) -> Result<i64, String> {
        Ok(self.meta("tag_parser_version")?.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    pub fn music_dir(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.meta("music_dir")?.map(PathBuf::from))
    }

    pub fn set_music_dir(&self, dir: &Path) -> Result<(), String> {
        self.set_meta("music_dir", &dir.display().to_string())
    }

    pub fn clear_library(&self) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb clear: {e}"))?;
        {
            let mut tracks = tx.open_table(TRACKS).map_err(|e| format!("redb clear: {e}"))?;
            let mut covers = tx.open_table(COVERS).map_err(|e| format!("redb clear: {e}"))?;
            let mut playlists = tx.open_table(PLAYLISTS).map_err(|e| format!("redb clear: {e}"))?;
            let track_keys: Vec<String> = tracks
                .iter()
                .map_err(|e| format!("redb clear: {e}"))?
                .filter_map(|item| item.ok().map(|(k, _)| k.value().to_string()))
                .collect();
            for key in track_keys {
                tracks.remove(key.as_str()).map_err(|e| format!("redb clear: {e}"))?;
            }
            let cover_keys: Vec<CoverHash> = covers
                .iter()
                .map_err(|e| format!("redb clear: {e}"))?
                .filter_map(|item| item.ok().map(|(k, _)| k.value()))
                .collect();
            for key in cover_keys {
                covers.remove(key).map_err(|e| format!("redb clear: {e}"))?;
            }
            let pl_keys: Vec<String> = playlists
                .iter()
                .map_err(|e| format!("redb clear: {e}"))?
                .filter_map(|item| item.ok().map(|(k, _)| k.value().to_string()))
                .collect();
            for key in pl_keys {
                playlists.remove(key.as_str()).map_err(|e| format!("redb clear: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb clear: {e}"))
    }

    pub fn load(&self, root: &Path) -> Result<Library, String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb read: {e}"))?;
        let table = rx.open_table(TRACKS).map_err(|e| format!("redb read tracks: {e}"))?;
        let mut tracks = Vec::new();
        for item in table.iter().map_err(|e| format!("redb read tracks: {e}"))? {
            let (k, v) = item.map_err(|e| format!("redb read tracks: {e}"))?;
            let Some(rec) = decode_track(v.value()) else {
                continue;
            };
            tracks.push(Track {
                path: PathBuf::from(k.value()),
                title: rec.title,
                artist: rec.artist,
                album: rec.album,
                duration: Duration::from_millis(rec.duration_ms),
                bitrate: rec.bitrate,
                sample_rate: rec.sample_rate,
                channels: rec.channels,
            });
        }
        drop(table);
        let playlists = self.load_playlists_in_tx(&rx, &tracks)?;
        Ok(Library {
            root: root.to_path_buf(),
            tracks,
            playlists,
        })
    }

    pub fn stamps(&self) -> Result<HashMap<String, TrackStamp>, String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb stamps: {e}"))?;
        let table = rx.open_table(TRACKS).map_err(|e| format!("redb stamps: {e}"))?;
        let mut out = HashMap::new();
        for item in table.iter().map_err(|e| format!("redb stamps: {e}"))? {
            let (k, v) = item.map_err(|e| format!("redb stamps: {e}"))?;
            if let Some(rec) = decode_track(v.value()) {
                out.insert(
                    k.value().to_string(),
                    TrackStamp {
                        size: rec.size,
                        mtime_ns: rec.mtime_ns,
                        tag_parser_version: rec.tag_parser_version,
                    },
                );
            }
        }
        Ok(out)
    }

    pub fn thumb(&self, path: &Path) -> Result<ThumbState, String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb thumb: {e}"))?;
        let tracks = rx.open_table(TRACKS).map_err(|e| format!("redb thumb: {e}"))?;
        let key = path_key(path);
        let Some(val) = tracks.get(key.as_str()).map_err(|e| format!("redb thumb: {e}"))? else {
            return Ok(ThumbState::Pending);
        };
        let Some(rec) = decode_track(val.value()) else {
            return Ok(ThumbState::Pending);
        };
        match rec.thumb {
            ThumbRef::Pending => Ok(ThumbState::Pending),
            ThumbRef::Missing => Ok(ThumbState::Missing),
            ThumbRef::Ready(hash) => {
                let covers = rx.open_table(COVERS).map_err(|e| format!("redb covers: {e}"))?;
                let out = match covers.get(hash).map_err(|e| format!("redb covers: {e}"))? {
                    Some(blob) => ThumbState::Ready(blob.value().to_vec()),
                    None => ThumbState::Pending,
                };
                Ok(out)
            }
        }
    }

    pub fn thumb_with_hash(&self, path: &Path) -> Result<(Option<CoverHash>, ThumbState), String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb thumb: {e}"))?;
        let tracks = rx.open_table(TRACKS).map_err(|e| format!("redb thumb: {e}"))?;
        let key = path_key(path);
        let Some(val) = tracks.get(key.as_str()).map_err(|e| format!("redb thumb: {e}"))? else {
            return Ok((None, ThumbState::Pending));
        };
        let Some(rec) = decode_track(val.value()) else {
            return Ok((None, ThumbState::Pending));
        };
        match rec.thumb {
            ThumbRef::Pending => Ok((None, ThumbState::Pending)),
            ThumbRef::Missing => Ok((None, ThumbState::Missing)),
            ThumbRef::Ready(hash) => {
                let covers = rx.open_table(COVERS).map_err(|e| format!("redb covers: {e}"))?;
                let out = match covers.get(hash).map_err(|e| format!("redb covers: {e}"))? {
                    Some(blob) => (Some(hash), ThumbState::Ready(blob.value().to_vec())),
                    None => (None, ThumbState::Pending),
                };
                Ok(out)
            }
        }
    }

    pub fn thumbs_batch(&self, paths: &[&Path]) -> Result<Vec<ThumbBatchItem>, String> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let rx = self.db.begin_read().map_err(|e| format!("redb thumbs batch: {e}"))?;
        let tracks = rx.open_table(TRACKS).map_err(|e| format!("redb thumbs batch: {e}"))?;
        let mut covers_table = None;
        let mut loaded_covers: HashMap<CoverHash, Option<Arc<[u8]>>> = HashMap::new();
        let mut out = Vec::with_capacity(paths.len());
        for path in paths {
            let key = path_key(path);
            let thumb_ref = tracks
                .get(key.as_str())
                .map_err(|e| format!("redb thumbs batch: {e}"))?
                .and_then(|v| decode_track(v.value()))
                .map(|rec| rec.thumb);
            let item = match thumb_ref {
                Some(ThumbRef::Missing) => ThumbBatchItem::Missing,
                Some(ThumbRef::Ready(hash)) => {
                    let cached = if let Some(entry) = loaded_covers.get(&hash) {
                        entry.clone()
                    } else {
                        if covers_table.is_none() {
                            covers_table = Some(
                                rx.open_table(COVERS).map_err(|e| format!("redb covers: {e}"))?,
                            );
                        }
                        let table = covers_table.as_ref().unwrap();
                        let loaded = table
                            .get(hash)
                            .map_err(|e| format!("redb covers: {e}"))?
                            .map(|blob| Arc::<[u8]>::from(blob.value()));
                        loaded_covers.insert(hash, loaded.clone());
                        loaded
                    };
                    match cached {
                        Some(arc) => ThumbBatchItem::Ready(hash, arc),
                        None => ThumbBatchItem::Pending,
                    }
                }
                Some(ThumbRef::Pending) | None => ThumbBatchItem::Pending,
            };
            out.push(item);
        }
        Ok(out)
    }

    pub fn checkpoint(&self) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb checkpoint: {e}"))?;
        tx.commit().map_err(|e| format!("redb checkpoint: {e}"))
    }

    pub fn set_thumb(&self, path: &Path, jpeg: Option<&[u8]>) -> Result<(), String> {
        let batch = [(path.to_path_buf(), jpeg.map(|b| b.to_vec()))];
        self.set_thumbs_batch(&batch)
    }

    pub fn set_thumbs_batch(&self, batch: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
        self.set_thumbs_batch_durable(batch, true)
    }

    pub fn set_thumbs_batch_durable(
        &self,
        batch: &[(PathBuf, Option<Vec<u8>>)],
        durable: bool,
    ) -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        let mut tx = self.db.begin_write().map_err(|e| format!("redb thumb batch: {e}"))?;
        if !durable {
            let _ = tx.set_durability(Durability::None);
        }
        {
            let mut tracks = tx.open_table(TRACKS).map_err(|e| format!("redb thumb batch: {e}"))?;
            let mut covers = tx.open_table(COVERS).map_err(|e| format!("redb thumb batch: {e}"))?;
            for (path, jpeg) in batch {
                let key = path_key(path);
                let existing = tracks
                    .get(key.as_str())
                    .map_err(|e| format!("redb thumb batch: {e}"))?
                    .and_then(|v| decode_track(v.value()));
                let Some(mut rec) = existing else {
                    continue;
                };
                rec.thumb = match jpeg {
                    Some(bytes) if !bytes.is_empty() => {
                        let hash = cover_fingerprint(bytes);
                        if covers.get(hash).map_err(|e| format!("redb covers: {e}"))?.is_none() {
                            covers
                                .insert(hash, bytes.as_slice())
                                .map_err(|e| format!("redb covers: {e}"))?;
                        }
                        ThumbRef::Ready(hash)
                    }
                    _ => ThumbRef::Missing,
                };
                let encoded = encode_track(&rec);
                tracks
                    .insert(key.as_str(), encoded.as_slice())
                    .map_err(|e| format!("redb thumb batch: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb thumb batch: {e}"))
    }

    pub fn paths_without_thumb(&self) -> Result<Vec<PathBuf>, String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb thumb: {e}"))?;
        let tracks = rx.open_table(TRACKS).map_err(|e| format!("redb thumb: {e}"))?;
        let mut out = Vec::new();
        for item in tracks.iter().map_err(|e| format!("redb thumb: {e}"))? {
            let (k, v) = item.map_err(|e| format!("redb thumb: {e}"))?;
            if let Some(rec) = decode_track(v.value()) {
                if matches!(rec.thumb, ThumbRef::Pending) {
                    out.push(PathBuf::from(k.value()));
                }
            }
        }
        Ok(out)
    }

    pub fn upsert_track(
        &self,
        track: &Track,
        stamp: &library::FileStamp,
        thumb: Option<&[u8]>,
    ) -> Result<(), String> {
        self.upsert_tracks_batch(&[(track.clone(), stamp.clone(), thumb.map(|b| b.to_vec()))])
    }

    pub fn upsert_tracks_batch(
        &self,
        batch: &[(Track, library::FileStamp, Option<Vec<u8>>)],
    ) -> Result<(), String> {
        self.upsert_tracks_batch_durable(batch, true)
    }

    pub fn upsert_tracks_batch_durable(
        &self,
        batch: &[(Track, library::FileStamp, Option<Vec<u8>>)],
        durable: bool,
    ) -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        let mut tx = self.db.begin_write().map_err(|e| format!("redb upsert: {e}"))?;
        if !durable {
            let _ = tx.set_durability(Durability::None);
        }
        {
            let mut tracks = tx.open_table(TRACKS).map_err(|e| format!("redb upsert: {e}"))?;
            let mut covers = tx.open_table(COVERS).map_err(|e| format!("redb covers: {e}"))?;
            for (track, stamp, thumb) in batch {
                let thumb_ref = match thumb {
                    None => ThumbRef::Pending,
                    Some(bytes) if bytes.is_empty() => ThumbRef::Missing,
                    Some(bytes) => {
                        let hash = cover_fingerprint(bytes);
                        if covers.get(hash).map_err(|e| format!("redb covers: {e}"))?.is_none() {
                            covers
                                .insert(hash, bytes.as_slice())
                                .map_err(|e| format!("redb covers: {e}"))?;
                        }
                        ThumbRef::Ready(hash)
                    }
                };
                let rec = TrackRecord {
                    size: stamp.size,
                    mtime_ns: stamp.mtime_ns,
                    tag_parser_version: TAG_PARSER_VERSION,
                    duration_ms: track.duration.as_millis() as u64,
                    bitrate: track.bitrate,
                    sample_rate: track.sample_rate,
                    channels: track.channels,
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    album: track.album.clone(),
                    thumb: thumb_ref,
                };
                let key = path_key(&track.path);
                let encoded = encode_track(&rec);
                tracks
                    .insert(key.as_str(), encoded.as_slice())
                    .map_err(|e| format!("redb upsert: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb upsert: {e}"))
    }

    pub fn delete_tracks(&self, paths: &[PathBuf]) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        let tx = self.db.begin_write().map_err(|e| format!("redb delete: {e}"))?;
        {
            let mut tracks = tx.open_table(TRACKS).map_err(|e| format!("redb delete: {e}"))?;
            for path in paths {
                let key = path_key(path);
                tracks.remove(key.as_str()).map_err(|e| format!("redb delete: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb delete: {e}"))
    }

    pub fn gc_orphan_covers(&self) -> Result<usize, String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb gc: {e}"))?;
        let removed;
        {
            let tracks = tx.open_table(TRACKS).map_err(|e| format!("redb gc: {e}"))?;
            let mut live: HashSet<CoverHash> = HashSet::new();
            for item in tracks.iter().map_err(|e| format!("redb gc: {e}"))? {
                let (_, v) = item.map_err(|e| format!("redb gc: {e}"))?;
                if let Some(rec) = decode_track(v.value()) {
                    if let ThumbRef::Ready(hash) = rec.thumb {
                        live.insert(hash);
                    }
                }
            }
            drop(tracks);
            let mut covers = tx.open_table(COVERS).map_err(|e| format!("redb gc: {e}"))?;
            let orphans: Vec<CoverHash> = covers
                .iter()
                .map_err(|e| format!("redb gc: {e}"))?
                .filter_map(|item| item.ok().map(|(k, _)| k.value()))
                .filter(|hash| !live.contains(hash))
                .collect();
            removed = orphans.len();
            for hash in orphans {
                covers.remove(hash).map_err(|e| format!("redb gc: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb gc: {e}"))?;
        Ok(removed)
    }

    pub fn replace_playlists(
        &self,
        _root: &Path,
        lists: &[Playlist],
        tracks: &[Track],
    ) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb playlists: {e}"))?;
        {
            let mut playlists =
                tx.open_table(PLAYLISTS).map_err(|e| format!("redb playlists: {e}"))?;
            let old_keys: Vec<String> = playlists
                .iter()
                .map_err(|e| format!("redb playlists: {e}"))?
                .filter_map(|item| item.ok().map(|(k, _)| k.value().to_string()))
                .collect();
            for key in old_keys {
                playlists.remove(key.as_str()).map_err(|e| format!("redb playlists: {e}"))?;
            }
            for list in lists {
                let entry_paths: Vec<String> = list
                    .entries
                    .iter()
                    .filter_map(|index| tracks.get(*index).map(|t| path_key(&t.path)))
                    .collect();
                let encoded = encode_playlist(&list.name, &entry_paths);
                let key = path_key(&list.path);
                playlists
                    .insert(key.as_str(), encoded.as_slice())
                    .map_err(|e| format!("redb playlists: {e}"))?;
            }
        }
        tx.commit().map_err(|e| format!("redb playlists: {e}"))
    }

    fn load_playlists_in_tx(
        &self,
        rx: &redb::ReadTransaction,
        tracks: &[Track],
    ) -> Result<Vec<Playlist>, String> {
        let mut by_path = HashMap::with_capacity(tracks.len());
        for (index, track) in tracks.iter().enumerate() {
            by_path.insert(path_key(&track.path), index);
        }
        let table = rx.open_table(PLAYLISTS).map_err(|e| format!("redb playlists: {e}"))?;
        let mut playlists = Vec::new();
        for item in table.iter().map_err(|e| format!("redb playlists: {e}"))? {
            let (k, v) = item.map_err(|e| format!("redb playlists: {e}"))?;
            let Some((name, raw_paths)) = decode_playlist(v.value()) else {
                continue;
            };
            let entries = raw_paths.iter().filter_map(|p| by_path.get(p).copied()).collect();
            playlists.push(Playlist {
                path: PathBuf::from(k.value()),
                name,
                entries,
            });
        }
        playlists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(playlists)
    }

    fn meta(&self, key: &str) -> Result<Option<String>, String> {
        let rx = self.db.begin_read().map_err(|e| format!("redb meta: {e}"))?;
        let table = rx.open_table(META).map_err(|e| format!("redb meta: {e}"))?;
        let out =
            table.get(key).map_err(|e| format!("redb meta: {e}"))?.map(|v| v.value().to_string());
        Ok(out)
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        let tx = self.db.begin_write().map_err(|e| format!("redb meta: {e}"))?;
        {
            let mut table = tx.open_table(META).map_err(|e| format!("redb meta: {e}"))?;
            table.insert(key, value).map_err(|e| format!("redb meta: {e}"))?;
        }
        tx.commit().map_err(|e| format!("redb meta: {e}"))
    }

    #[cfg(test)]
    fn cover_count(&self) -> usize {
        let rx = self.db.begin_read().unwrap();
        let covers = rx.open_table(COVERS).unwrap();
        covers.iter().unwrap().count()
    }
}

pub fn sync_directory(
    dir: &Path,
    store: Store,
    tx: Sender<SyncEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) {
    let fail = |_error: String| {
        let _ = tx.send(SyncEvent::Ready(Vec::new()));
        let _ = tx.send(SyncEvent::Done);
        notify();
    };
    if let Err(error) = store.set_music_dir(dir) {
        fail(error);
        return;
    }
    let disk = library::snapshot(dir);
    let known = match store.stamps() {
        Ok(known) => known,
        Err(error) => {
            fail(error);
            return;
        }
    };
    let parser = store.tag_parser_version().unwrap_or(0);
    let mut dirty = Vec::new();
    let mut seen = HashSet::new();
    for file in &disk.audio {
        let key = path_key(&file.path);
        seen.insert(key.clone());
        match known.get(&key) {
            None => dirty.push((file.clone(), true)),
            Some(stamp)
                if stamp.size != file.size
                    || stamp.mtime_ns != file.mtime_ns
                    || stamp.tag_parser_version != TAG_PARSER_VERSION
                    || parser != TAG_PARSER_VERSION =>
            {
                dirty.push((file.clone(), false));
            }
            Some(_) => {}
        }
    }
    let removed: Vec<PathBuf> =
        known.keys().filter(|path| !seen.contains(*path)).map(PathBuf::from).collect();
    if let Err(error) = store.delete_tracks(&removed) {
        fail(error);
        return;
    }

    let mut added = Vec::new();
    let mut updated = Vec::new();
    let dirty_total = dirty.len();
    if dirty_total > 0 {
        let _ = tx.send(SyncEvent::Progress(0, dirty_total));
        notify();

        let worker_count = if dirty_total <= 4 {
            1
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get().clamp(2, 8))
                .unwrap_or(4)
                .min(dirty_total)
        };
        let queue = Arc::new(Mutex::new(VecDeque::from(dirty)));
        let (res_tx, res_rx) = std::sync::mpsc::channel::<(Track, library::FileStamp, bool)>();
        let mut handles = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let queue = Arc::clone(&queue);
            let res_tx = res_tx.clone();
            handles.push(std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                        q.pop_front()
                    };
                    let Some((file, is_new)) = job else {
                        break;
                    };
                    let track = library::read_track(file.path.clone());
                    if res_tx.send((track, file, is_new)).is_err() {
                        break;
                    }
                }
            }));
        }
        drop(res_tx);

        let step = if dirty_total <= 64 {
            1
        } else {
            8
        };
        let mut batch: Vec<(Track, library::FileStamp, Option<Vec<u8>>)> = Vec::with_capacity(64);
        let mut done = 0usize;
        while let Ok((track, file, is_new)) = res_rx.recv() {
            batch.push((track.clone(), file, None));
            if is_new {
                added.push(track);
            } else {
                updated.push(track);
            }
            done += 1;
            if batch.len() >= 64 {
                if let Err(error) = store.upsert_tracks_batch_durable(&batch, false) {
                    fail(error);
                    for h in handles {
                        let _ = h.join();
                    }
                    return;
                }
                batch.clear();
            }
            if done % step == 0 || done == dirty_total {
                let _ = tx.send(SyncEvent::Progress(done, dirty_total));
                notify();
            }
        }
        if !batch.is_empty() {
            if let Err(error) = store.upsert_tracks_batch_durable(&batch, false) {
                fail(error);
                for h in handles {
                    let _ = h.join();
                }
                return;
            }
        }
        for h in handles {
            let _ = h.join();
        }
    }

    if !removed.is_empty() || !updated.is_empty() {
        let _ = store.gc_orphan_covers();
    }

    let tracks = match store.load(dir) {
        Ok(lib) => lib.tracks,
        Err(error) => {
            fail(error);
            return;
        }
    };
    let lists = library::playlists_from_files(dir, &tracks, &disk.playlists);
    if let Err(error) = store.replace_playlists(dir, &lists, &tracks) {
        fail(error);
        return;
    }
    let _ = store.set_meta("tag_parser_version", &TAG_PARSER_VERSION.to_string());
    let missing = store.paths_without_thumb().unwrap_or_default();
    let _ = tx.send(SyncEvent::Patch(LibraryPatch {
        added,
        updated,
        removed,
        playlists: Some(
            lists
                .iter()
                .map(|list| PlaylistDraft {
                    path: list.path.clone(),
                    name: list.name.clone(),
                    track_paths: list
                        .entries
                        .iter()
                        .filter_map(|index| tracks.get(*index).map(|track| track.path.clone()))
                        .collect(),
                })
                .collect(),
        ),
    }));
    let _ = tx.send(SyncEvent::Ready(missing));
    let _ = tx.send(SyncEvent::Done);
    notify();
}

pub fn spawn_thumb_worker(
    root: PathBuf,
    store: Store,
    cmd_rx: Receiver<ThumbCommand>,
    evt_tx: Sender<ThumbEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        run_thumb_worker(root, store, cmd_rx, evt_tx, notify);
    })
}

fn run_thumb_worker(
    root: PathBuf,
    store: Store,
    cmd_rx: Receiver<ThumbCommand>,
    evt_tx: Sender<ThumbEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) {
    let cache = Arc::new(library::CoverCache::new(Some(root)));
    let worker_count =
        std::thread::available_parallelism().map(|n| n.get().clamp(2, 6)).unwrap_or(4);
    let (job_tx, job_rx) = std::sync::mpsc::sync_channel::<PathBuf>(worker_count);
    let job_rx = Arc::new(Mutex::new(job_rx));
    let (out_tx, out_rx) = std::sync::mpsc::channel::<(PathBuf, Option<Vec<u8>>)>();
    let mut workers = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let job_rx = Arc::clone(&job_rx);
        let out_tx = out_tx.clone();
        let cache = Arc::clone(&cache);
        workers.push(std::thread::spawn(move || {
            loop {
                let path = {
                    let rx = job_rx.lock().unwrap_or_else(|error| error.into_inner());
                    rx.recv()
                };
                let Ok(path) = path else {
                    break;
                };
                let jpeg = cache.thumbnail_jpeg(&path);
                if out_tx.send((path, jpeg)).is_err() {
                    break;
                }
            }
        }));
    }
    drop(out_tx);

    let mut urgent: VecDeque<PathBuf> = VecDeque::new();
    let mut idle: VecDeque<PathBuf> = VecDeque::new();
    let mut started: HashSet<String> = HashSet::new();
    let mut done_set: HashSet<String> = HashSet::new();
    let mut requested: HashSet<String> = HashSet::new();
    let mut pending_db: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    let mut pending_lookup: HashMap<String, Option<(CoverHash, Arc<[u8]>)>> = HashMap::new();
    let mut last_flush = Instant::now();
    let mut last_durable = Instant::now();
    let mut dirty_durable = false;
    let mut inflight = 0usize;

    let handle_cmd =
        |cmd: ThumbCommand,
         urgent: &mut VecDeque<PathBuf>,
         idle: &mut VecDeque<PathBuf>,
         started: &mut HashSet<String>,
         done_set: &mut HashSet<String>,
         requested: &mut HashSet<String>,
         pending_lookup: &mut HashMap<String, Option<(CoverHash, Arc<[u8]>)>>| {
            match cmd {
                ThumbCommand::Prioritize(paths) => {
                    let mut to_prepend = Vec::new();
                    for path in paths {
                        let key = path_key(&path);
                        requested.insert(key.clone());
                        if done_set.contains(&key) {
                            if let Some(cached) = pending_lookup.get(&key) {
                                let (hash, jpeg) = match cached {
                                    Some((h, arc)) => (Some(*h), Some(Arc::clone(arc))),
                                    None => (None, None),
                                };
                                let _ = evt_tx.send(ThumbEvent {
                                    path: key,
                                    hash,
                                    jpeg,
                                });
                                notify();
                                continue;
                            }
                            match store.thumb_with_hash(&path) {
                                Ok((hash, ThumbState::Ready(bytes))) => {
                                    let _ = evt_tx.send(ThumbEvent {
                                        path: key,
                                        hash,
                                        jpeg: Some(Arc::from(bytes)),
                                    });
                                    notify();
                                    continue;
                                }
                                Ok((_, ThumbState::Missing)) => {
                                    let _ = evt_tx.send(ThumbEvent {
                                        path: key,
                                        hash: None,
                                        jpeg: None,
                                    });
                                    notify();
                                    continue;
                                }
                                Ok((_, ThumbState::Pending)) | Err(_) => {
                                    done_set.remove(&key);
                                    started.remove(&key);
                                }
                            }
                        }
                        if !started.contains(&key) {
                            to_prepend.push(path);
                        }
                    }
                    for path in to_prepend.into_iter().rev() {
                        urgent.push_front(path);
                    }
                }
                ThumbCommand::Backfill(paths) => {
                    for path in paths {
                        let key = path_key(&path);
                        if !started.contains(&key) {
                            idle.push_back(path);
                        }
                    }
                }
                ThumbCommand::Invalidate(paths) => {
                    for path in paths {
                        let key = path_key(&path);
                        started.remove(&key);
                        done_set.remove(&key);
                        requested.remove(&key);
                        pending_lookup.remove(&key);
                        idle.push_back(path);
                    }
                }
            }
        };

    let record_result =
        |path: PathBuf,
         jpeg: Option<Vec<u8>>,
         inflight: &mut usize,
         done_set: &mut HashSet<String>,
         requested: &HashSet<String>,
         pending_db: &mut Vec<(PathBuf, Option<Vec<u8>>)>,
         pending_lookup: &mut HashMap<String, Option<(CoverHash, Arc<[u8]>)>>| {
            *inflight = inflight.saturating_sub(1);
            let key = path_key(&path);
            done_set.insert(key.clone());
            let hash = jpeg.as_deref().map(cover_fingerprint);
            let arc = jpeg.as_deref().map(Arc::<[u8]>::from);
            pending_lookup.insert(key.clone(), hash.zip(arc.clone()));
            if requested.contains(&key) {
                let _ = evt_tx.send(ThumbEvent {
                    path: key,
                    hash,
                    jpeg: arc,
                });
                notify();
            }
            pending_db.push((path, jpeg));
        };

    loop {
        let mut disconnected = false;
        loop {
            match cmd_rx.try_recv() {
                Ok(cmd) => handle_cmd(
                    cmd,
                    &mut urgent,
                    &mut idle,
                    &mut started,
                    &mut done_set,
                    &mut requested,
                    &mut pending_lookup,
                ),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }
        if disconnected {
            break;
        }

        while inflight < worker_count {
            let next = urgent.pop_front().or_else(|| idle.pop_front());
            let Some(path) = next else {
                break;
            };
            let key = path_key(&path);
            if !started.insert(key.clone()) {
                continue;
            }
            match store.thumb_with_hash(&path) {
                Ok((hash, ThumbState::Ready(bytes))) => {
                    done_set.insert(key.clone());
                    if requested.contains(&key) {
                        let _ = evt_tx.send(ThumbEvent {
                            path: key,
                            hash,
                            jpeg: Some(Arc::from(bytes)),
                        });
                        notify();
                    }
                    continue;
                }
                Ok((_, ThumbState::Missing)) => {
                    done_set.insert(key.clone());
                    if requested.contains(&key) {
                        let _ = evt_tx.send(ThumbEvent {
                            path: key,
                            hash: None,
                            jpeg: None,
                        });
                        notify();
                    }
                    continue;
                }
                Ok((_, ThumbState::Pending)) | Err(_) => {}
            }
            if job_tx.send(path).is_err() {
                inflight = 0;
                break;
            }
            inflight += 1;
        }

        if dirty_durable && last_durable.elapsed() >= Duration::from_secs(5) {
            if pending_db.is_empty() {
                let _ = store.checkpoint();
                dirty_durable = false;
                last_durable = Instant::now();
            } else {
                flush_pending(
                    &store,
                    &mut pending_db,
                    &mut pending_lookup,
                    &mut last_flush,
                    true,
                    &mut dirty_durable,
                    &mut last_durable,
                );
            }
        } else if pending_db.len() >= 64
            || (!pending_db.is_empty() && last_flush.elapsed() >= Duration::from_millis(600))
        {
            flush_pending(
                &store,
                &mut pending_db,
                &mut pending_lookup,
                &mut last_flush,
                false,
                &mut dirty_durable,
                &mut last_durable,
            );
        }

        if inflight == 0 && urgent.is_empty() && idle.is_empty() {
            if !pending_db.is_empty() {
                flush_pending(
                    &store,
                    &mut pending_db,
                    &mut pending_lookup,
                    &mut last_flush,
                    true,
                    &mut dirty_durable,
                    &mut last_durable,
                );
            } else if dirty_durable {
                let _ = store.checkpoint();
                dirty_durable = false;
                last_durable = Instant::now();
            }
            match cmd_rx.recv() {
                Ok(cmd) => handle_cmd(
                    cmd,
                    &mut urgent,
                    &mut idle,
                    &mut started,
                    &mut done_set,
                    &mut requested,
                    &mut pending_lookup,
                ),
                Err(_) => break,
            }
            continue;
        }

        match out_rx.recv_timeout(Duration::from_millis(30)) {
            Ok((path, jpeg)) => {
                record_result(
                    path,
                    jpeg,
                    &mut inflight,
                    &mut done_set,
                    &requested,
                    &mut pending_db,
                    &mut pending_lookup,
                );
                while let Ok((path, jpeg)) = out_rx.try_recv() {
                    record_result(
                        path,
                        jpeg,
                        &mut inflight,
                        &mut done_set,
                        &requested,
                        &mut pending_db,
                        &mut pending_lookup,
                    );
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    drop(job_tx);
    while let Ok((path, jpeg)) = out_rx.recv() {
        record_result(
            path,
            jpeg,
            &mut inflight,
            &mut done_set,
            &requested,
            &mut pending_db,
            &mut pending_lookup,
        );
    }
    if !pending_db.is_empty() {
        flush_pending(
            &store,
            &mut pending_db,
            &mut pending_lookup,
            &mut last_flush,
            true,
            &mut dirty_durable,
            &mut last_durable,
        );
    } else if dirty_durable {
        let _ = store.checkpoint();
    }
    for worker in workers {
        let _ = worker.join();
    }
}

fn flush_pending(
    store: &Store,
    pending_db: &mut Vec<(PathBuf, Option<Vec<u8>>)>,
    pending_lookup: &mut HashMap<String, Option<(CoverHash, Arc<[u8]>)>>,
    last_flush: &mut Instant,
    durable: bool,
    dirty_durable: &mut bool,
    last_durable: &mut Instant,
) {
    if pending_db.is_empty() {
        return;
    }
    let batch = std::mem::take(pending_db);
    let _ = store.set_thumbs_batch_durable(&batch, durable);
    pending_lookup.clear();
    let now = Instant::now();
    *last_flush = now;
    if durable {
        *dirty_durable = false;
        *last_durable = now;
    } else {
        *dirty_durable = true;
    }
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db() -> PathBuf {
        std::env::temp_dir().join(format!(
            "kaltvox-db-{}-{}.redb",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ))
    }

    fn make_track(path: PathBuf) -> (Track, library::FileStamp) {
        let track = Track {
            path: path.clone(),
            title: "T".into(),
            artist: "A".into(),
            album: "Al".into(),
            duration: Duration::from_secs(10),
            bitrate: Some(320),
            sample_rate: Some(44100),
            channels: Some(2),
        };
        let stamp = library::FileStamp {
            path,
            size: 1,
            mtime_ns: 1,
        };
        (track, stamp)
    }

    #[test]
    fn redb_library_roundtrip_and_cover_dedup() {
        let path = temp_db();
        let store = Store::open(&path).unwrap();
        assert_eq!(store.tag_parser_version().unwrap(), TAG_PARSER_VERSION);
        let root = PathBuf::from("/music");
        let (mut t1, s1) = make_track(root.join("a.mp3"));
        t1.title = "Song".into();
        let (t2, s2) = make_track(root.join("b.mp3"));
        let shared_jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4];

        store.upsert_track(&t1, &s1, Some(&shared_jpeg)).unwrap();
        store.upsert_track(&t2, &s2, Some(&shared_jpeg)).unwrap();
        // Same cover stored only once in COVERS table.
        assert_eq!(store.cover_count(), 1);

        let loaded = store.load(&root).unwrap();
        assert_eq!(loaded.tracks.len(), 2);
        assert_eq!(loaded.tracks[0].title, "Song");
        assert_eq!(loaded.tracks[0].bitrate, Some(320));
        let stamps = store.stamps().unwrap();
        assert_eq!(stamps.get(&path_key(&t1.path)).unwrap().size, 1);

        // Removing both tracks leaves an orphan cover which GC removes.
        store.delete_tracks(&[t1.path.clone(), t2.path.clone()]).unwrap();
        assert!(store.load(&root).unwrap().tracks.is_empty());
        assert_eq!(store.gc_orphan_covers().unwrap(), 1);
        assert_eq!(store.cover_count(), 0);
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn thumb_state_lifecycle_and_upsert_invalidation() {
        let path = temp_db();
        let store = Store::open(&path).unwrap();
        let (t1, s1) = make_track(PathBuf::from("/music/1.mp3"));
        let (t2, s2) = make_track(PathBuf::from("/music/2.mp3"));
        store.upsert_track(&t1, &s1, None).unwrap();
        store.upsert_track(&t2, &s2, None).unwrap();

        assert_eq!(store.thumb(&t1.path).unwrap(), ThumbState::Pending);
        assert_eq!(store.paths_without_thumb().unwrap().len(), 2);

        store.set_thumb(&t1.path, None).unwrap();
        assert_eq!(store.thumb(&t1.path).unwrap(), ThumbState::Missing);
        assert_eq!(store.paths_without_thumb().unwrap(), vec![t2.path.clone()]);

        // Modifying a track resets its thumb back to Pending.
        store.upsert_track(&t1, &s1, None).unwrap();
        assert_eq!(store.thumb(&t1.path).unwrap(), ThumbState::Pending);
        assert_eq!(store.paths_without_thumb().unwrap().len(), 2);

        store
            .set_thumbs_batch(&[
                (t1.path.clone(), Some(vec![0xFF, 0xD8, 0xFF])),
                (t2.path.clone(), None),
            ])
            .unwrap();
        assert_eq!(store.thumb(&t1.path).unwrap(), ThumbState::Ready(vec![0xFF, 0xD8, 0xFF]));
        assert_eq!(store.thumb(&t2.path).unwrap(), ThumbState::Missing);
        assert!(store.paths_without_thumb().unwrap().is_empty());

        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn thumb_worker_prioritizes_and_delivers_completed() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let root = std::env::temp_dir().join(format!(
            "kaltvox-worker-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let with_cover = root.join("with_cover");
        let no_cover = root.join("no_cover");
        std::fs::create_dir_all(&with_cover).unwrap();
        std::fs::create_dir_all(&no_cover).unwrap();

        let img = image::RgbImage::from_pixel(64, 64, image::Rgb([10, 200, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
            .encode(img.as_raw(), 64, 64, image::ExtendedColorType::Rgb8)
            .unwrap();
        std::fs::write(with_cover.join("Cover.jpg"), &jpeg).unwrap();

        let db_path = root.join("library.redb");
        let store = Store::open(&db_path).unwrap();
        let mut all_paths = Vec::new();
        for i in 0..8 {
            let p = no_cover.join(format!("empty_{i}.mp3"));
            std::fs::write(&p, b"not-audio").unwrap();
            let (t, s) = make_track(p.clone());
            store.upsert_track(&t, &s, None).unwrap();
            all_paths.push(p);
        }
        let target = with_cover.join("target.mp3");
        std::fs::write(&target, b"not-audio").unwrap();
        let (t, s) = make_track(target.clone());
        store.upsert_track(&t, &s, None).unwrap();
        all_paths.push(target.clone());

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let (evt_tx, evt_rx) = std::sync::mpsc::channel();
        let notified = Arc::new(AtomicUsize::new(0));
        let notified_cb = Arc::clone(&notified);
        let handle = spawn_thumb_worker(
            root.clone(),
            store.clone(),
            cmd_rx,
            evt_tx,
            Arc::new(move || {
                notified_cb.fetch_add(1, Ordering::Relaxed);
            }),
        );

        cmd_tx.send(ThumbCommand::Backfill(all_paths)).unwrap();
        cmd_tx.send(ThumbCommand::Prioritize(vec![target.clone()])).unwrap();

        let first = evt_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first.path, path_key(&target));
        assert!(first.jpeg.is_some());
        assert!(first.hash.is_some());
        assert!(notified.load(Ordering::Relaxed) >= 1);

        // Re-prioritizing an already-completed track still delivers its ThumbEvent.
        cmd_tx.send(ThumbCommand::Prioritize(vec![target.clone()])).unwrap();
        let again = evt_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(again.path, path_key(&target));
        assert!(again.jpeg.is_some());

        drop(cmd_tx);
        let _ = handle.join();
        drop(store);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn thumbs_batch_deduplicates_and_non_durable_persists_after_checkpoint() {
        let db = temp_db();
        let store = Store::open(&db).unwrap();
        let p1 = PathBuf::from("/music/a1.flac");
        let p2 = PathBuf::from("/music/a2.flac");
        let p3 = PathBuf::from("/music/missing.flac");
        let p4 = PathBuf::from("/music/pending.flac");

        let batch: Vec<(Track, library::FileStamp, Option<Vec<u8>>)> = [&p1, &p2, &p3, &p4]
            .into_iter()
            .map(|p| {
                let (t, s) = make_track(p.clone());
                (t, s, None)
            })
            .collect();
        store.upsert_tracks_batch_durable(&batch, false).unwrap();

        let img = vec![0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4];
        store
            .set_thumbs_batch_durable(
                &[
                    (p1.clone(), Some(img.clone())),
                    (p2.clone(), Some(img.clone())),
                    (p3.clone(), None),
                ],
                false,
            )
            .unwrap();
        store.checkpoint().unwrap();

        drop(store);
        let reopened = Store::open(&db).unwrap();
        assert_eq!(reopened.cover_count(), 1);
        let items = reopened.thumbs_batch(&[&p1, &p2, &p3, &p4]).unwrap();
        assert_eq!(items.len(), 4);
        match (&items[0], &items[1]) {
            (ThumbBatchItem::Ready(h1, b1), ThumbBatchItem::Ready(h2, b2)) => {
                assert_eq!(h1, h2);
                assert_eq!(b1.as_ref(), img.as_slice());
                assert!(Arc::ptr_eq(b1, b2));
            }
            _ => panic!("expected Ready items sharing Arc"),
        }
        assert!(matches!(items[2], ThumbBatchItem::Missing));
        assert!(matches!(items[3], ThumbBatchItem::Pending));

        drop(reopened);
        let _ = std::fs::remove_file(&db);
    }
}
