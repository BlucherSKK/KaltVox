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

//! SQLite library. The player shows this immediately, then patches it from a directory diff.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, params};

use crate::library::{self, Library, Playlist, Track};

pub const SCHEMA_VERSION: i64 = 2;
pub const TAG_PARSER_VERSION: i64 = 1;

pub struct Store {
    conn: Connection,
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

pub enum SyncEvent {
    Patch(LibraryPatch),
    Progress(usize, usize),
    /// Tag diff is in memory; carries paths whose `thumb IS NULL` for background backfill.
    Ready(Vec<PathBuf>),
    Done,
}

pub enum ThumbCommand {
    /// Currently visible / playing tracks — jump to the front of the urgent queue in order.
    Prioritize(Vec<PathBuf>),
    /// Background backlog of tracks with `thumb IS NULL`.
    Backfill(Vec<PathBuf>),
    /// Invalidate modified tracks so they can be re-extracted.
    Invalidate(Vec<PathBuf>),
}

pub struct ThumbEvent {
    pub path: String,
    pub jpeg: Option<Vec<u8>>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .map_err(|error| format!("cannot open {}: {error}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(|error| format!("sqlite busy_timeout: {error}"))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|error| format!("sqlite wal: {error}"))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|error| format!("sqlite synchronous: {error}"))?;
        let store = Self {
            conn,
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS tracks (
                    path TEXT PRIMARY KEY,
                    size INTEGER NOT NULL,
                    mtime_ns INTEGER NOT NULL,
                    title TEXT NOT NULL,
                    artist TEXT NOT NULL,
                    album TEXT NOT NULL,
                    duration_ms INTEGER NOT NULL,
                    bitrate INTEGER,
                    sample_rate INTEGER,
                    channels INTEGER,
                    tag_parser_version INTEGER NOT NULL,
                    thumb BLOB
                );
                CREATE TABLE IF NOT EXISTS playlists (
                    path TEXT PRIMARY KEY,
                    name TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS playlist_entries (
                    playlist_path TEXT NOT NULL,
                    position INTEGER NOT NULL,
                    track_path TEXT NOT NULL,
                    PRIMARY KEY (playlist_path, position)
                );",
            )
            .map_err(|error| format!("sqlite schema: {error}"))?;
        let version =
            self.meta("schema_version")?.and_then(|value| value.parse::<i64>().ok()).unwrap_or(0);
        if version > SCHEMA_VERSION {
            return Err(format!("library database schema {version} is newer than this player"));
        }
        if version < 2 {
            let _ = self.conn.execute("ALTER TABLE tracks ADD COLUMN thumb BLOB", []);
        }
        if version < SCHEMA_VERSION {
            self.set_meta("schema_version", &SCHEMA_VERSION.to_string())?;
        }
        if self.meta("tag_parser_version")?.is_none() {
            self.set_meta("tag_parser_version", &TAG_PARSER_VERSION.to_string())?;
        }
        Ok(())
    }

    pub fn tag_parser_version(&self) -> Result<i64, String> {
        Ok(self.meta("tag_parser_version")?.and_then(|value| value.parse().ok()).unwrap_or(0))
    }

    pub fn music_dir(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.meta("music_dir")?.map(PathBuf::from))
    }

    pub fn set_music_dir(&self, dir: &Path) -> Result<(), String> {
        self.set_meta("music_dir", &dir.display().to_string())
    }

    pub fn clear_library(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "DELETE FROM playlist_entries; DELETE FROM playlists; DELETE FROM tracks;",
            )
            .map_err(|error| format!("sqlite clear: {error}"))
    }

    pub fn load(&self, root: &Path) -> Result<Library, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT path, title, artist, album, duration_ms, bitrate, sample_rate, channels
                 FROM tracks ORDER BY path",
            )
            .map_err(|error| format!("sqlite read tracks: {error}"))?;
        let tracks = stmt
            .query_map([], |row| {
                Ok(Track {
                    path: PathBuf::from(row.get::<_, String>(0)?),
                    title: row.get(1)?,
                    artist: row.get(2)?,
                    album: row.get(3)?,
                    duration: Duration::from_millis(row.get::<_, i64>(4)?.max(0) as u64),
                    bitrate: row.get::<_, Option<i64>>(5)?.map(|value| value as u32),
                    sample_rate: row.get::<_, Option<i64>>(6)?.map(|value| value as u32),
                    channels: row.get::<_, Option<i64>>(7)?.map(|value| value as u8),
                })
            })
            .map_err(|error| format!("sqlite read tracks: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("sqlite read tracks: {error}"))?;
        let playlists = self.load_playlists(&tracks)?;
        Ok(Library {
            root: root.to_path_buf(),
            tracks,
            playlists,
        })
    }

    pub fn stamps(&self) -> Result<HashMap<String, TrackStamp>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, size, mtime_ns, tag_parser_version FROM tracks")
            .map_err(|error| format!("sqlite stamps: {error}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    TrackStamp {
                        size: row.get::<_, i64>(1)? as u64,
                        mtime_ns: row.get(2)?,
                        tag_parser_version: row.get(3)?,
                    },
                ))
            })
            .map_err(|error| format!("sqlite stamps: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("sqlite stamps: {error}"))?;
        Ok(rows.into_iter().collect())
    }

    pub fn thumb(&self, path: &Path) -> Result<ThumbState, String> {
        let blob = self
            .conn
            .query_row("SELECT thumb FROM tracks WHERE path = ?1", [path_key(path)], |row| {
                row.get::<_, Option<Vec<u8>>>(0)
            })
            .optional()
            .map(|row| row.flatten())
            .map_err(|error| format!("sqlite thumb: {error}"))?;
        Ok(match blob {
            None => ThumbState::Pending,
            Some(bytes) if bytes.is_empty() => ThumbState::Missing,
            Some(bytes) => ThumbState::Ready(bytes),
        })
    }

    pub fn set_thumb(&self, path: &Path, jpeg: Option<&[u8]>) -> Result<(), String> {
        let value = jpeg.unwrap_or(&[]);
        self.conn
            .execute("UPDATE tracks SET thumb = ?1 WHERE path = ?2", params![value, path_key(path)])
            .map_err(|error| format!("sqlite thumb: {error}"))?;
        Ok(())
    }

    pub fn set_thumbs_batch(&self, batch: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
        if batch.is_empty() {
            return Ok(());
        }
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|error| format!("sqlite thumb batch: {error}"))?;
        {
            let mut stmt = tx
                .prepare("UPDATE tracks SET thumb = ?1 WHERE path = ?2")
                .map_err(|error| format!("sqlite thumb batch: {error}"))?;
            for (path, jpeg) in batch {
                let value = jpeg.as_deref().unwrap_or(&[]);
                stmt.execute(params![value, path_key(path)])
                    .map_err(|error| format!("sqlite thumb batch: {error}"))?;
            }
        }
        tx.commit().map_err(|error| format!("sqlite thumb batch: {error}"))
    }

    pub fn paths_without_thumb(&self) -> Result<Vec<PathBuf>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT path FROM tracks WHERE thumb IS NULL ORDER BY path")
            .map_err(|error| format!("sqlite thumb: {error}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| format!("sqlite thumb: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("sqlite thumb: {error}"))?;
        Ok(rows.into_iter().map(PathBuf::from).collect())
    }

    pub fn upsert_track(
        &self,
        track: &Track,
        stamp: &library::FileStamp,
        thumb: Option<&[u8]>,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO tracks (
                    path, size, mtime_ns, title, artist, album, duration_ms,
                    bitrate, sample_rate, channels, tag_parser_version, thumb
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(path) DO UPDATE SET
                    size = excluded.size,
                    mtime_ns = excluded.mtime_ns,
                    title = excluded.title,
                    artist = excluded.artist,
                    album = excluded.album,
                    duration_ms = excluded.duration_ms,
                    bitrate = excluded.bitrate,
                    sample_rate = excluded.sample_rate,
                    channels = excluded.channels,
                    tag_parser_version = excluded.tag_parser_version,
                    thumb = excluded.thumb",
                params![
                    path_key(&track.path),
                    stamp.size as i64,
                    stamp.mtime_ns,
                    track.title,
                    track.artist,
                    track.album,
                    track.duration.as_millis() as i64,
                    track.bitrate.map(|value| value as i64),
                    track.sample_rate.map(|value| value as i64),
                    track.channels.map(|value| value as i64),
                    TAG_PARSER_VERSION,
                    thumb,
                ],
            )
            .map_err(|error| format!("sqlite upsert: {error}"))?;
        Ok(())
    }

    pub fn delete_tracks(&self, paths: &[PathBuf]) -> Result<(), String> {
        let tx =
            self.conn.unchecked_transaction().map_err(|error| format!("sqlite delete: {error}"))?;
        for path in paths {
            tx.execute("DELETE FROM tracks WHERE path = ?1", [path_key(path)])
                .map_err(|error| format!("sqlite delete: {error}"))?;
        }
        tx.commit().map_err(|error| format!("sqlite delete: {error}"))
    }

    pub fn replace_playlists(
        &self,
        root: &Path,
        lists: &[Playlist],
        tracks: &[Track],
    ) -> Result<(), String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|error| format!("sqlite playlists: {error}"))?;
        tx.execute("DELETE FROM playlist_entries", [])
            .map_err(|error| format!("sqlite playlists: {error}"))?;
        tx.execute("DELETE FROM playlists", [])
            .map_err(|error| format!("sqlite playlists: {error}"))?;
        for list in lists {
            tx.execute(
                "INSERT INTO playlists (path, name) VALUES (?1, ?2)",
                params![path_key(&list.path), list.name],
            )
            .map_err(|error| format!("sqlite playlists: {error}"))?;
            for (position, index) in list.entries.iter().enumerate() {
                let Some(track) = tracks.get(*index) else {
                    continue;
                };
                tx.execute(
                    "INSERT INTO playlist_entries (playlist_path, position, track_path)
                     VALUES (?1, ?2, ?3)",
                    params![path_key(&list.path), position as i64, path_key(&track.path)],
                )
                .map_err(|error| format!("sqlite playlists: {error}"))?;
            }
        }
        let _ = root;
        tx.commit().map_err(|error| format!("sqlite playlists: {error}"))
    }

    fn load_playlists(&self, tracks: &[Track]) -> Result<Vec<Playlist>, String> {
        let mut by_path = HashMap::with_capacity(tracks.len());
        for (index, track) in tracks.iter().enumerate() {
            by_path.insert(path_key(&track.path), index);
        }
        let mut stmt = self
            .conn
            .prepare("SELECT path, name FROM playlists ORDER BY name")
            .map_err(|error| format!("sqlite playlists: {error}"))?;
        let lists = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| format!("sqlite playlists: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("sqlite playlists: {error}"))?;
        let mut playlists = Vec::new();
        for (path, name) in lists {
            let mut entries_stmt = self
                .conn
                .prepare(
                    "SELECT track_path FROM playlist_entries
                     WHERE playlist_path = ?1 ORDER BY position",
                )
                .map_err(|error| format!("sqlite playlists: {error}"))?;
            let entries = entries_stmt
                .query_map([&path], |row| row.get::<_, String>(0))
                .map_err(|error| format!("sqlite playlists: {error}"))?
                .filter_map(|path| path.ok())
                .filter_map(|path| by_path.get(&path).copied())
                .collect();
            playlists.push(Playlist {
                path: PathBuf::from(path),
                name,
                entries,
            });
        }
        Ok(playlists)
    }

    fn meta(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| row.get(0))
            .optional()
            .map_err(|error| format!("sqlite meta: {error}"))
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|error| format!("sqlite meta: {error}"))?;
        Ok(())
    }
}

pub fn sync_directory(
    dir: &Path,
    db_path: &Path,
    tx: Sender<SyncEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) {
    let fail = |error: String| {
        let _ = error;
        let _ = tx.send(SyncEvent::Ready(Vec::new()));
        let _ = tx.send(SyncEvent::Done);
        notify();
    };
    let store = match Store::open(db_path) {
        Ok(store) => store,
        Err(error) => {
            fail(error);
            return;
        }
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
    }
    let step = if dirty_total <= 64 {
        1
    } else {
        8
    };
    for (index, (file, is_new)) in dirty.iter().enumerate() {
        let track = library::read_track(file.path.clone());
        if let Err(error) = store.upsert_track(&track, file, None) {
            fail(error);
            return;
        }
        if *is_new {
            added.push(track);
        } else {
            updated.push(track);
        }
        let done = index + 1;
        if done % step == 0 || done == dirty_total {
            let _ = tx.send(SyncEvent::Progress(done, dirty_total));
            notify();
        }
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
    db_path: PathBuf,
    cmd_rx: Receiver<ThumbCommand>,
    evt_tx: Sender<ThumbEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) {
    std::thread::spawn(move || {
        run_thumb_worker(root, db_path, cmd_rx, evt_tx, notify);
    });
}

fn run_thumb_worker(
    root: PathBuf,
    db_path: PathBuf,
    cmd_rx: Receiver<ThumbCommand>,
    evt_tx: Sender<ThumbEvent>,
    notify: Arc<dyn Fn() + Send + Sync>,
) {
    let store = match Store::open(&db_path) {
        Ok(store) => store,
        Err(_) => return,
    };
    let cache = Arc::new(library::CoverCache::new(Some(root)));
    let worker_count = 4usize;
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
    let mut last_flush = Instant::now();
    let mut inflight = 0usize;

    let handle_cmd = |cmd: ThumbCommand,
                      urgent: &mut VecDeque<PathBuf>,
                      idle: &mut VecDeque<PathBuf>,
                      started: &mut HashSet<String>,
                      done_set: &mut HashSet<String>,
                      requested: &mut HashSet<String>,
                      pending_db: &mut Vec<(PathBuf, Option<Vec<u8>>)>,
                      last_flush: &mut Instant| {
        match cmd {
            ThumbCommand::Prioritize(paths) => {
                let mut to_prepend = Vec::new();
                for path in paths {
                    let key = path_key(&path);
                    requested.insert(key.clone());
                    if done_set.contains(&key) {
                        flush_pending(&store, pending_db, last_flush);
                        match store.thumb(&path) {
                            Ok(ThumbState::Ready(bytes)) => {
                                let _ = evt_tx.send(ThumbEvent {
                                    path: key,
                                    jpeg: Some(bytes),
                                });
                                notify();
                                continue;
                            }
                            Ok(ThumbState::Missing) => {
                                let _ = evt_tx.send(ThumbEvent {
                                    path: key,
                                    jpeg: None,
                                });
                                notify();
                                continue;
                            }
                            Ok(ThumbState::Pending) | Err(_) => {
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
                    idle.push_back(path);
                }
            }
        }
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
                    &mut pending_db,
                    &mut last_flush,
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
            match store.thumb(&path) {
                Ok(ThumbState::Ready(bytes)) => {
                    done_set.insert(key.clone());
                    if requested.contains(&key) {
                        let _ = evt_tx.send(ThumbEvent {
                            path: key,
                            jpeg: Some(bytes),
                        });
                        notify();
                    }
                    continue;
                }
                Ok(ThumbState::Missing) => {
                    done_set.insert(key.clone());
                    if requested.contains(&key) {
                        let _ = evt_tx.send(ThumbEvent {
                            path: key,
                            jpeg: None,
                        });
                        notify();
                    }
                    continue;
                }
                Ok(ThumbState::Pending) | Err(_) => {}
            }
            if job_tx.send(path).is_err() {
                inflight = 0;
                break;
            }
            inflight += 1;
        }

        if pending_db.len() >= 16
            || (!pending_db.is_empty()
                && (inflight == 0 || last_flush.elapsed() >= Duration::from_millis(150)))
        {
            flush_pending(&store, &mut pending_db, &mut last_flush);
        }

        if inflight == 0 && urgent.is_empty() && idle.is_empty() {
            match cmd_rx.recv() {
                Ok(cmd) => handle_cmd(
                    cmd,
                    &mut urgent,
                    &mut idle,
                    &mut started,
                    &mut done_set,
                    &mut requested,
                    &mut pending_db,
                    &mut last_flush,
                ),
                Err(_) => break,
            }
            continue;
        }

        match out_rx.recv_timeout(Duration::from_millis(30)) {
            Ok((path, jpeg)) => {
                inflight = inflight.saturating_sub(1);
                let key = path_key(&path);
                done_set.insert(key.clone());
                if requested.contains(&key) {
                    let _ = evt_tx.send(ThumbEvent {
                        path: key,
                        jpeg: jpeg.clone(),
                    });
                    notify();
                }
                pending_db.push((path, jpeg));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    drop(job_tx);
    while let Ok((path, jpeg)) = out_rx.recv() {
        let key = path_key(&path);
        if requested.contains(&key) {
            let _ = evt_tx.send(ThumbEvent {
                path: key,
                jpeg: jpeg.clone(),
            });
            notify();
        }
        pending_db.push((path, jpeg));
    }
    flush_pending(&store, &mut pending_db, &mut last_flush);
    for worker in workers {
        let _ = worker.join();
    }
}

fn flush_pending(
    store: &Store,
    pending_db: &mut Vec<(PathBuf, Option<Vec<u8>>)>,
    last_flush: &mut Instant,
) {
    if pending_db.is_empty() {
        return;
    }
    let batch = std::mem::take(pending_db);
    let _ = store.set_thumbs_batch(&batch);
    *last_flush = Instant::now();
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_db() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "kaltvox-db-{}-{}.sqlite",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        path
    }

    #[test]
    fn wal_library_roundtrip_and_patch_identity() {
        let path = temp_db();
        let store = Store::open(&path).unwrap();
        assert_eq!(
            store.conn.query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0)).unwrap(),
            "wal"
        );
        assert_eq!(store.tag_parser_version().unwrap(), TAG_PARSER_VERSION);
        let root = PathBuf::from("/music");
        let track = Track {
            path: root.join("a.mp3"),
            title: "Song".into(),
            artist: "A".into(),
            album: "Album".into(),
            duration: Duration::from_secs(3),
            bitrate: Some(320),
            sample_rate: Some(44100),
            channels: Some(2),
        };
        let stamp = library::FileStamp {
            path: track.path.clone(),
            size: 10,
            mtime_ns: 20,
        };
        store.upsert_track(&track, &stamp, None).unwrap();
        let loaded = store.load(&root).unwrap();
        assert_eq!(loaded.tracks.len(), 1);
        assert_eq!(loaded.tracks[0].title, "Song");
        assert_eq!(loaded.tracks[0].bitrate, Some(320));
        let stamps = store.stamps().unwrap();
        let saved = stamps.get(&path_key(&track.path)).unwrap();
        assert_eq!(saved.size, 10);
        assert_eq!(saved.mtime_ns, 20);
        store.delete_tracks(&[track.path.clone()]).unwrap();
        assert!(store.load(&root).unwrap().tracks.is_empty());
        let _ = std::fs::remove_file(&path);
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

        // Modifying a track resets its thumb back to NULL (Pending).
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

        let db_path = root.join("library.db");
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
        spawn_thumb_worker(
            root.clone(),
            db_path.clone(),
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
        assert!(notified.load(Ordering::Relaxed) >= 1);

        // Re-prioritizing an already-completed track still delivers its ThumbEvent.
        cmd_tx.send(ThumbCommand::Prioritize(vec![target.clone()])).unwrap();
        let again = evt_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(again.path, path_key(&target));
        assert!(again.jpeg.is_some());

        drop(cmd_tx);
        let _ = std::fs::remove_dir_all(&root);
    }
}
