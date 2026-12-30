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

//! Music folder scan and m3u playlists stored in the folder root.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use lofty::config::{ParseOptions, ParsingMode, WriteOptions};
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::{Accessor, ItemKey, Tag};

const AUDIO_EXT: &[&str] =
    &["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac", "aiff", "aif", "wv"];

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Duration,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Playlist {
    pub path: PathBuf,
    pub name: String,
    pub entries: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Library {
    pub root: PathBuf,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

impl Track {
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            self.path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled")
        } else {
            &self.title
        }
    }
}

pub fn load_library(root: &Path) -> Result<Library, String> {
    load_library_reporting(root, &mut |_, _| {})
}

pub fn load_library_reporting(
    root: &Path,
    report: &mut dyn FnMut(usize, usize),
) -> Result<Library, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a folder", root.display()));
    }
    let mut files = Vec::new();
    walk(root, 0, &mut files);
    files.sort();
    let total = files.len();
    report(0, total);
    let mut tracks = Vec::with_capacity(total);
    for (index, path) in files.into_iter().enumerate() {
        tracks.push(read_track(path));
        report(index + 1, total);
    }
    tracks.sort_by(|a, b| {
        a.display_title()
            .to_lowercase()
            .cmp(&b.display_title().to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    let playlists = load_playlists(root, &tracks)?;
    Ok(Library {
        root: root.to_path_buf(),
        tracks,
        playlists,
    })
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 16 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, depth + 1, out);
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXT.iter().any(|ext| ext.eq_ignore_ascii_case(e)))
        .unwrap_or(false)
}

pub(crate) fn read_track(path: PathBuf) -> Track {
    let fallback = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
    let mut track = Track {
        path,
        title: fallback,
        artist: String::new(),
        album: String::new(),
        duration: Duration::ZERO,
        bitrate: None,
        sample_rate: None,
        channels: None,
    };
    if let Ok(tagged) = Probe::open(&track.path)
        .and_then(|probe| probe.options(probe_options(&track.path).read_cover_art(false)).read())
    {
        let props = tagged.properties();
        track.duration = props.duration();
        track.bitrate = props.audio_bitrate();
        track.sample_rate = props.sample_rate();
        track.channels = props.channels();
        if let Some(tag) = tagged.primary_tag() {
            if let Some(title) = tag.title() {
                let title = title.trim();
                if !title.is_empty() {
                    track.title = title.to_string();
                }
            }
            if let Some(artist) = tag.artist() {
                track.artist = artist.trim().to_string();
            }
            if let Some(album) = tag.album() {
                track.album = album.trim().to_string();
            }
        }
    }
    track
}

const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "webp"];

pub fn bytes_fingerprint(bytes: &[u8]) -> (usize, u64, u64) {
    let mut h1 = 0xcbf29ce484222325u64;
    let mut h2 = 0x84222325cbf29ce4u64;
    for &b in bytes {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x00000100000001b3);
    }
    for &b in bytes.iter().rev() {
        h2 ^= u64::from(b);
        h2 = h2.wrapping_mul(0x00000100000001b3);
    }
    (bytes.len(), h1, h2)
}

pub struct CoverCache {
    root: Option<PathBuf>,
    decoded: Mutex<HashMap<(usize, u64, u64), Option<Vec<u8>>>>,
    dir_covers: Mutex<HashMap<PathBuf, Vec<PathBuf>>>,
    dir_sibling_covers: Mutex<HashMap<PathBuf, Option<Vec<u8>>>>,
}

impl CoverCache {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            decoded: Mutex::new(HashMap::new()),
            dir_covers: Mutex::new(HashMap::new()),
            dir_sibling_covers: Mutex::new(HashMap::new()),
        }
    }

    pub fn thumbnail_jpeg(&self, path: &Path) -> Option<Vec<u8>> {
        let dir = path.parent();
        let is_subfolder =
            dir.is_some_and(|d| self.root.is_some() && self.root.as_deref() != Some(d));
        if let Some(jpeg) = self.embedded_thumbnail(path) {
            if is_subfolder {
                if let Some(d) = dir {
                    let mut guard =
                        self.dir_sibling_covers.lock().unwrap_or_else(|e| e.into_inner());
                    if !matches!(guard.get(d), Some(Some(_))) {
                        guard.insert(d.to_path_buf(), Some(jpeg.clone()));
                    }
                }
            }
            return Some(jpeg);
        }
        let dir = dir?;
        let candidates = self.dir_cover_candidates(dir);
        for file in candidates {
            if let Ok(bytes) = fs::read(&file) {
                if !bytes.is_empty() {
                    if let Some(jpeg) = self.encode_thumb_cached(&bytes) {
                        return Some(jpeg);
                    }
                }
            }
        }
        if is_subfolder {
            return self.dir_sibling_thumbnail(dir, path);
        }
        None
    }

    fn dir_sibling_thumbnail(&self, dir: &Path, skip: &Path) -> Option<Vec<u8>> {
        {
            let guard = self.dir_sibling_covers.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = guard.get(dir) {
                return cached.clone();
            }
        }
        let mut siblings = Vec::new();
        if let Ok(rd) = fs::read_dir(dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.is_file() && is_audio(&path) && path != skip {
                    siblings.push(path);
                }
            }
        }
        siblings.sort();
        let mut found = None;
        for sibling in siblings {
            if let Some(jpeg) = self.embedded_thumbnail(&sibling) {
                found = Some(jpeg);
                break;
            }
        }
        let mut guard = self.dir_sibling_covers.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(Some(existing)) = guard.get(dir) {
            return Some(existing.clone());
        }
        guard.insert(dir.to_path_buf(), found.clone());
        found
    }

    fn embedded_thumbnail(&self, path: &Path) -> Option<Vec<u8>> {
        let candidates = embedded_picture_candidates(path);
        for data in candidates {
            if let Some(jpeg) = self.encode_thumb_cached(&data) {
                return Some(jpeg);
            }
        }
        None
    }

    fn encode_thumb_cached(&self, data: &[u8]) -> Option<Vec<u8>> {
        let key = bytes_fingerprint(data);
        {
            let guard = self.decoded.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = guard.get(&key) {
                return cached.clone();
            }
        }
        let encoded = decode_and_encode_thumb(data);
        let mut guard = self.decoded.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(key, encoded.clone());
        encoded
    }

    fn dir_cover_candidates(&self, dir: &Path) -> Vec<PathBuf> {
        {
            let guard = self.dir_covers.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = guard.get(dir) {
                return cached.clone();
            }
        }
        let found = discover_dir_covers(dir, self.root.as_deref());
        let mut guard = self.dir_covers.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(dir.to_path_buf(), found.clone());
        found
    }
}

pub fn thumbnail_jpeg(path: &Path) -> Option<Vec<u8>> {
    CoverCache::new(None).thumbnail_jpeg(path)
}

pub fn encode_thumbnail_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    decode_and_encode_thumb(bytes)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackMetadata {
    pub title: String,
    pub artist: String,
    pub album_artist: String,
    pub album: String,
    pub year: String,
    pub track_number: String,
    pub track_total: String,
    pub disc_number: String,
    pub disc_total: String,
    pub genre: String,
    pub comment: String,
    pub composer: String,
    pub original_artist: String,
    pub copyright: String,
}

#[derive(Clone, Debug)]
pub enum CoverEdit {
    Keep,
    Replace(Vec<u8>),
    Remove,
}

#[derive(Clone, Debug)]
pub struct LoadedTrackMetadata {
    pub meta: TrackMetadata,
    pub embedded_cover: Option<Vec<u8>>,
    pub format_label: String,
    pub duration: Duration,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub file_size: u64,
}

pub fn file_stamp(path: &Path) -> Result<FileStamp, String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("Не удалось прочитать файл {}: {e}", path.display()))?;
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|time| time.as_nanos() as i64)
        .unwrap_or(0);
    Ok(FileStamp {
        path: path.to_path_buf(),
        size: meta.len(),
        mtime_ns,
    })
}

fn format_file_type(file_type: FileType, path: &Path) -> String {
    match file_type {
        FileType::Mpeg => "MP3".to_string(),
        FileType::Flac => "FLAC".to_string(),
        FileType::Mp4 => "M4A / MP4".to_string(),
        FileType::Vorbis => "OGG Vorbis".to_string(),
        FileType::Opus => "Opus".to_string(),
        FileType::Wav => "WAV".to_string(),
        FileType::Aiff => "AIFF".to_string(),
        FileType::WavPack => "WavPack".to_string(),
        FileType::Aac => "AAC".to_string(),
        _ => path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_uppercase())
            .unwrap_or_else(|| "Audio".to_string()),
    }
}

pub fn read_track_metadata(path: &Path) -> Result<LoadedTrackMetadata, String> {
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let tagged = Probe::open(path)
        .map_err(|e| format!("Не удалось открыть файл: {e}"))?
        .options(probe_options(path))
        .read()
        .map_err(|e| format!("Не удалось прочитать теги: {e}"))?;
    let props = tagged.properties();
    let format_label = format_file_type(tagged.file_type(), path);
    let mut meta = TrackMetadata::default();
    let mut embedded_cover = None;
    if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
        meta.title = tag.title().map(|v| v.to_string()).unwrap_or_default();
        meta.artist = tag.artist().map(|v| v.to_string()).unwrap_or_default();
        meta.album_artist = tag.get_string(ItemKey::AlbumArtist).unwrap_or("").to_string();
        meta.album = tag.album().map(|v| v.to_string()).unwrap_or_default();
        meta.year = tag.date().map(|d| d.year.to_string()).unwrap_or_default();
        meta.track_number = tag.track().map(|v| v.to_string()).unwrap_or_default();
        meta.track_total = tag.track_total().map(|v| v.to_string()).unwrap_or_default();
        meta.disc_number = tag.disk().map(|v| v.to_string()).unwrap_or_default();
        meta.disc_total = tag.disk_total().map(|v| v.to_string()).unwrap_or_default();
        meta.genre = tag.genre().map(|v| v.to_string()).unwrap_or_default();
        meta.comment = tag.comment().map(|v| v.to_string()).unwrap_or_default();
        meta.composer = tag.get_string(ItemKey::Composer).unwrap_or("").to_string();
        meta.original_artist = tag.get_string(ItemKey::OriginalArtist).unwrap_or("").to_string();
        meta.copyright = tag.get_string(ItemKey::CopyrightMessage).unwrap_or("").to_string();

        let pics = tag.pictures();
        let chosen = pics
            .iter()
            .find(|p| p.pic_type() == PictureType::CoverFront && !p.data().is_empty())
            .or_else(|| pics.iter().find(|p| !p.data().is_empty()));
        embedded_cover = chosen.map(|p| p.data().to_vec());
    }
    Ok(LoadedTrackMetadata {
        meta,
        embedded_cover,
        format_label,
        duration: props.duration(),
        bitrate: props.audio_bitrate(),
        sample_rate: props.sample_rate(),
        channels: props.channels(),
        file_size,
    })
}

fn parse_optional_u16(raw: &str, label: &str) -> Result<Option<u16>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let value =
        trimmed.parse::<u16>().map_err(|_| format!("Поле «{label}» должно быть целым числом."))?;
    Ok(Some(value))
}

fn parse_optional_u32(raw: &str, label: &str) -> Result<Option<u32>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let value =
        trimmed.parse::<u32>().map_err(|_| format!("Поле «{label}» должно быть целым числом."))?;
    Ok(Some(value))
}

fn set_or_remove_text(tag: &mut Tag, key: ItemKey, raw: &str) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        tag.remove_key(key);
    } else {
        tag.insert_text(key, trimmed.to_string());
    }
}

fn prepare_cover_picture(raw_bytes: &[u8]) -> Result<Picture, String> {
    let decoded = image::load_from_memory(raw_bytes)
        .map_err(|e| format!("Не удалось декодировать изображение обложки: {e}"))?;
    let detected = match raw_bytes {
        [0xFF, 0xD8, ..] => Some(MimeType::Jpeg),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some(MimeType::Png),
        [b'G', b'I', b'F', 0x38, 0x37 | 0x39, b'a', ..] => Some(MimeType::Gif),
        [b'B', b'M', ..] => Some(MimeType::Bmp),
        [b'I', b'I', 0x2A, 0x00, ..] | [b'M', b'M', 0x00, 0x2A, ..] => Some(MimeType::Tiff),
        _ => None,
    };
    let (data, mime) = if let Some(mime) = detected {
        (raw_bytes.to_vec(), mime)
    } else {
        let rgb = decoded.to_rgb8();
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
        enc.encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
            .map_err(|e| format!("Не удалось конвертировать обложку в JPEG: {e}"))?;
        (out, MimeType::Jpeg)
    };
    Ok(Picture::unchecked(data).pic_type(PictureType::CoverFront).mime_type(mime).build())
}

pub fn write_track_metadata(
    path: &Path,
    meta: &TrackMetadata,
    cover: &CoverEdit,
) -> Result<Track, String> {
    let year = parse_optional_u16(&meta.year, "Год")?;
    let track_number = parse_optional_u32(&meta.track_number, "Номер трека")?;
    let track_total = parse_optional_u32(&meta.track_total, "Всего треков")?;
    let disc_number = parse_optional_u32(&meta.disc_number, "Номер диска")?;
    let disc_total = parse_optional_u32(&meta.disc_total, "Всего дисков")?;

    let prepared_picture = match cover {
        CoverEdit::Replace(bytes) => Some(prepare_cover_picture(bytes)?),
        CoverEdit::Keep | CoverEdit::Remove => None,
    };

    let mut tagged = Probe::open(path)
        .map_err(|e| format!("Не удалось открыть файл: {e}"))?
        .options(probe_options(path))
        .read()
        .map_err(|e| format!("Не удалось прочитать теги: {e}"))?;

    if tagged.primary_tag_mut().is_none() {
        let tag_type = tagged.primary_tag_type();
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "Формат файла не поддерживает редактирование тегов.".to_string())?;

    set_or_remove_text(tag, ItemKey::TrackTitle, &meta.title);
    set_or_remove_text(tag, ItemKey::TrackArtist, &meta.artist);
    set_or_remove_text(tag, ItemKey::AlbumArtist, &meta.album_artist);
    set_or_remove_text(tag, ItemKey::AlbumTitle, &meta.album);
    set_or_remove_text(tag, ItemKey::Genre, &meta.genre);
    set_or_remove_text(tag, ItemKey::Comment, &meta.comment);
    set_or_remove_text(tag, ItemKey::Composer, &meta.composer);
    set_or_remove_text(tag, ItemKey::OriginalArtist, &meta.original_artist);
    set_or_remove_text(tag, ItemKey::CopyrightMessage, &meta.copyright);

    if let Some(y) = year {
        tag.set_date(Timestamp {
            year: y,
            month: None,
            day: None,
            hour: None,
            minute: None,
            second: None,
        });
    } else {
        tag.remove_date();
    }
    if let Some(n) = track_number {
        tag.set_track(n);
    } else {
        tag.remove_track();
    }
    if let Some(n) = track_total {
        tag.set_track_total(n);
    } else {
        tag.remove_track_total();
    }
    if let Some(n) = disc_number {
        tag.set_disk(n);
    } else {
        tag.remove_disk();
    }
    if let Some(n) = disc_total {
        tag.set_disk_total(n);
    } else {
        tag.remove_disk_total();
    }

    match cover {
        CoverEdit::Keep => {}
        CoverEdit::Remove => {
            while !tag.pictures().is_empty() {
                tag.remove_picture(0);
            }
        }
        CoverEdit::Replace(_) => {
            if let Some(pic) = prepared_picture {
                while !tag.pictures().is_empty() {
                    tag.remove_picture(0);
                }
                tag.push_picture(pic);
            }
        }
    }

    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("Не удалось сохранить теги в файл: {e}"))?;

    Ok(read_track(path.to_path_buf()))
}

pub fn cover_bytes(path: &Path) -> Option<Vec<u8>> {
    if let Some(bytes) = embedded_picture_candidates(path).into_iter().next() {
        return Some(bytes);
    }
    let dir = path.parent()?;
    for file in discover_dir_covers(dir, None) {
        if let Ok(bytes) = fs::read(&file) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

/// Relaxed mode skips a broken ID3 frame instead of discarding the rest of the tag.
/// FLAC that already begins with `fLaC` must not be scanned for a later `ID3` byte
/// sequence: lofty will treat one inside APPLICATION or SEEKTABLE as a tag header,
/// seek past the real marker, and fail with "file missing fLaC stream marker".
fn probe_options(path: &Path) -> ParseOptions {
    let mut options = ParseOptions::new().parsing_mode(ParsingMode::Relaxed);
    if starts_with_magic(path, b"fLaC") {
        options = options.max_junk_bytes(0);
    }
    options
}

fn starts_with_magic(path: &Path, magic: &[u8]) -> bool {
    let mut buf = [0u8; 4];
    if magic.len() > buf.len() {
        return false;
    }
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    match file.read(&mut buf) {
        Ok(n) if n >= magic.len() => &buf[..magic.len()] == magic,
        _ => false,
    }
}

fn embedded_picture_candidates(path: &Path) -> Vec<Vec<u8>> {
    let options = probe_options(path).read_properties(false);
    let Ok(tagged) = Probe::open(path).and_then(|probe| probe.options(options).read()) else {
        return Vec::new();
    };
    let primary_type = tagged.primary_tag_type();
    let mut items: Vec<(bool, bool, usize, Vec<u8>)> = Vec::new();
    for tag in tagged.tags() {
        let is_primary = tag.tag_type() == primary_type;
        for pic in tag.pictures() {
            let data = pic.data();
            if data.is_empty() {
                continue;
            }
            let is_front = pic.pic_type() == PictureType::CoverFront;
            items.push((is_primary, is_front, data.len(), data.to_vec()));
        }
    }
    items.sort_by_key(|(is_primary, is_front, len, _)| (!*is_primary, !*is_front, Reverse(*len)));
    items.into_iter().map(|(_, _, _, data)| data).collect()
}

fn decode_and_encode_thumb(data: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(data).ok()?;
    let thumb = if image.width() > 256 || image.height() > 256 {
        image.resize(256, 256, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let rgb = thumb.to_rgb8();
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 75);
    encoder.encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

const ART_SUBDIRS: &[&str] = &["scans", "scan", "artwork", "covers", "cover"];

fn discover_dir_covers(dir: &Path, root: Option<&Path>) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let is_root = root == Some(dir);
    let mut found: Vec<(u8, String, PathBuf)> = Vec::new();
    let mut art_dirs: Vec<PathBuf> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if is_art_subdir(&path) {
                art_dirs.push(path);
            }
            continue;
        }
        if let Some(item) = rank_cover_file(&path, is_root) {
            found.push(item);
        }
    }
    for art_dir in art_dirs {
        let Ok(rd) = fs::read_dir(&art_dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(item) = rank_cover_file(&path, false) {
                found.push(item);
            }
        }
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.into_iter().map(|(_, _, path)| path).collect()
}

fn is_art_subdir(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| ART_SUBDIRS.iter().any(|art| art.eq_ignore_ascii_case(name)))
}

fn rank_cover_file(path: &Path, is_root: bool) -> Option<(u8, String, PathBuf)> {
    let is_image = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXT.iter().any(|ext| ext.eq_ignore_ascii_case(e)));
    if !is_image {
        return None;
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    let rank = match stem.as_str() {
        "cover" | "front" => 0,
        "folder" | "album" | "albumart" | "albumartsmall" | "artwork" | "art" => 1,
        s if s.contains("cover") || s.contains("front") || s.contains("folder") => 2,
        _ if !is_root => 3,
        _ => return None,
    };
    let lower_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    Some((rank, lower_name, path.to_path_buf()))
}

#[derive(Clone)]
pub struct FileStamp {
    pub path: PathBuf,
    pub size: u64,
    pub mtime_ns: i64,
}

pub struct DiskSnapshot {
    pub audio: Vec<FileStamp>,
    pub playlists: Vec<PathBuf>,
}

pub fn snapshot(root: &Path) -> DiskSnapshot {
    let mut snap = DiskSnapshot {
        audio: Vec::new(),
        playlists: Vec::new(),
    };
    snapshot_dir(root, 0, &mut snap);
    snap.audio.sort_by(|a, b| a.path.cmp(&b.path));
    snap.playlists.sort();
    snap
}

fn snapshot_dir(dir: &Path, depth: usize, out: &mut DiskSnapshot) {
    if depth > 16 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            snapshot_dir(&path, depth + 1, out);
            continue;
        }
        if is_m3u(&path) {
            out.playlists.push(path);
            continue;
        }
        if !is_audio(&path) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_nanos() as i64)
            .unwrap_or(0);
        out.audio.push(FileStamp {
            path,
            size: meta.len(),
            mtime_ns,
        });
    }
}

pub fn playlists_from_files(root: &Path, tracks: &[Track], files: &[PathBuf]) -> Vec<Playlist> {
    let mut by_path = std::collections::HashMap::with_capacity(tracks.len());
    for (index, track) in tracks.iter().enumerate() {
        by_path.insert(track.path.clone(), index);
    }
    let mut lists = Vec::new();
    for path in files {
        if !is_m3u(path) {
            continue;
        }
        let text = fs::read_to_string(path).unwrap_or_default();
        let entries = parse_m3u(&text)
            .into_iter()
            .filter_map(|line| {
                if line.contains("://") {
                    return None;
                }
                let raw = PathBuf::from(line);
                let full = if raw.is_absolute() {
                    raw
                } else {
                    root.join(raw)
                };
                by_path.get(&full).copied().or_else(|| {
                    let canon = fs::canonicalize(&full).ok()?;
                    by_path
                        .iter()
                        .find(|(path, _)| fs::canonicalize(path).ok().as_ref() == Some(&canon))
                        .map(|(_, index)| *index)
                })
            })
            .collect();
        let name =
            path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("playlist").to_string();
        lists.push(Playlist {
            path: path.clone(),
            name,
            entries,
        });
    }
    lists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    lists
}

fn load_playlists(root: &Path, tracks: &[Track]) -> Result<Vec<Playlist>, String> {
    let snap = snapshot(root);
    Ok(playlists_from_files(root, tracks, &snap.playlists))
}

fn is_m3u(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8"))
        .unwrap_or(false)
}

pub fn parse_m3u(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        out.push(line.to_string());
    }
    out
}

fn resolve_entries(root: &Path, tracks: &[Track], lines: &[String]) -> Vec<usize> {
    let mut entries = Vec::new();
    for line in lines {
        if line.contains("://") {
            continue;
        }
        let path = PathBuf::from(line);
        let full = if path.is_absolute() {
            path
        } else {
            root.join(path)
        };
        if let Some(index) = tracks.iter().position(|t| same_file(&t.path, &full)) {
            entries.push(index);
        }
    }
    entries
}

fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

pub fn playlist_file_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Playlist name is empty".into());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err("Playlist name cannot include a folder".into());
    }
    let stem =
        name.strip_suffix(".m3u").or_else(|| name.strip_suffix(".m3u8")).unwrap_or(name).trim();
    if stem.is_empty() || stem == "." || stem == ".." {
        return Err("Playlist name is not a file name".into());
    }
    Ok(format!("{stem}.m3u"))
}

pub fn create_playlist(root: &Path, name: &str) -> Result<Playlist, String> {
    let file_name = playlist_file_name(name)?;
    let path = root.join(&file_name);
    if path.exists() {
        return Err(format!("{file_name} already exists"));
    }
    fs::write(&path, "#EXTM3U\n").map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name).to_string();
    Ok(Playlist {
        path,
        name,
        entries: Vec::new(),
    })
}

pub fn write_playlist(root: &Path, playlist: &Playlist, tracks: &[Track]) -> Result<(), String> {
    let mut body = String::from("#EXTM3U\n");
    for index in &playlist.entries {
        let Some(track) = tracks.get(*index) else {
            continue;
        };
        let secs = track.duration.as_secs();
        let label = if track.artist.is_empty() {
            track.display_title().to_string()
        } else {
            format!("{} - {}", track.artist, track.display_title())
        };
        body.push_str(&format!("#EXTINF:{secs},{label}\n"));
        body.push_str(&relative_to_root(root, &track.path));
        body.push('\n');
    }
    fs::write(&playlist.path, body)
        .map_err(|e| format!("cannot write {}: {e}", playlist.path.display()))
}

pub fn delete_playlist(playlist: &Playlist) -> Result<(), String> {
    if playlist.path.exists() {
        fs::remove_file(&playlist.path)
            .map_err(|e| format!("cannot remove {}: {e}", playlist.path.display()))?;
    }
    Ok(())
}

fn relative_to_root(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| path.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "kaltvox-lib-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn new_playlist_is_an_m3u_in_the_media_root() {
        let root = temp_dir();
        let nested = root.join("album");
        fs::create_dir_all(&nested).unwrap();
        let playlist = create_playlist(&root, "Night Bus").unwrap();
        assert_eq!(playlist.path.parent(), Some(root.as_path()));
        assert_eq!(playlist.path.extension().and_then(|e| e.to_str()), Some("m3u"));
        assert!(playlist.path.is_file());
        assert!(parse_m3u(&fs::read_to_string(&playlist.path).unwrap()).is_empty());
        let err = create_playlist(&root, "Night Bus").unwrap_err();
        assert!(err.contains("already exists"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn m3u_roundtrip_keeps_relative_paths() {
        let root = temp_dir();
        fs::create_dir_all(root.join("a")).unwrap();
        let audio = root.join("a").join("song.mp3");
        fs::write(&audio, b"not-audio").unwrap();
        let tracks = vec![Track {
            path: audio.clone(),
            title: "Song".into(),
            artist: "A".into(),
            album: String::new(),
            duration: Duration::from_secs(12),
            bitrate: None,
            sample_rate: None,
            channels: None,
        }];
        let playlist = Playlist {
            path: root.join("mix.m3u"),
            name: "mix".into(),
            entries: vec![0],
        };
        write_playlist(&root, &playlist, &tracks).unwrap();
        let text = fs::read_to_string(&playlist.path).unwrap();
        let lines = parse_m3u(&text);
        assert_eq!(lines, vec!["a/song.mp3".to_string()]);
        assert_eq!(resolve_entries(&root, &tracks, &lines), vec![0]);
        let _ = fs::remove_dir_all(&root);
    }

    fn sample_jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 128])
        });
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80);
        enc.encode(img.as_raw(), w, h, image::ExtendedColorType::Rgb8).unwrap();
        out
    }

    fn sample_tiff(w: u32, h: u32) -> Vec<u8> {
        use image::ImageEncoder;
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x % 256) as u8, 90, (y % 256) as u8])
        });
        let mut out = Vec::new();
        let enc = image::codecs::tiff::TiffEncoder::new(std::io::Cursor::new(&mut out));
        enc.write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8).unwrap();
        out
    }

    fn push_flac_block(out: &mut Vec<u8>, block_type: u8, last: bool, data: &[u8]) {
        let len = data.len() as u32;
        let mut head = block_type & 0x7f;
        if last {
            head |= 0x80;
        }
        out.push(head);
        out.push(((len >> 16) & 0xff) as u8);
        out.push(((len >> 8) & 0xff) as u8);
        out.push((len & 0xff) as u8);
        out.extend_from_slice(data);
    }

    fn flac_streaminfo() -> [u8; 34] {
        let mut streaminfo = [0u8; 34];
        streaminfo[10] = 0x0A;
        streaminfo[11] = 0xC4;
        streaminfo[12] = 0x42;
        streaminfo[13] = 0xF0;
        streaminfo
    }

    fn flac_picture_payload(pic_data: &[u8]) -> Vec<u8> {
        let mime = b"image/jpeg";
        let mut pic = Vec::new();
        pic.extend_from_slice(&3u32.to_be_bytes());
        pic.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        pic.extend_from_slice(mime);
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&0u32.to_be_bytes());
        pic.extend_from_slice(&(pic_data.len() as u32).to_be_bytes());
        pic.extend_from_slice(pic_data);
        pic
    }

    fn minimal_flac_with_picture(pic_data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"fLaC");
        push_flac_block(&mut out, 0, false, &flac_streaminfo());
        push_flac_block(&mut out, 6, true, &flac_picture_payload(pic_data));
        out
    }

    fn flac_with_false_id3_before_picture(pic_data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"fLaC");
        push_flac_block(&mut out, 0, false, &flac_streaminfo());
        let mut app = b"test".to_vec();
        app.extend_from_slice(b"ID3\x03\x00\x00\x00\x00\x01\x10");
        app.resize(64, 0);
        push_flac_block(&mut out, 2, false, &app);
        push_flac_block(&mut out, 6, true, &flac_picture_payload(pic_data));
        out
    }

    fn synchsafe(n: u32) -> [u8; 4] {
        [
            ((n >> 21) & 0x7f) as u8,
            ((n >> 14) & 0x7f) as u8,
            ((n >> 7) & 0x7f) as u8,
            (n & 0x7f) as u8,
        ]
    }

    fn id3v23_short_tipl_with_apic(jpeg: &[u8]) -> Vec<u8> {
        let mut apic_body = Vec::new();
        apic_body.push(0);
        apic_body.extend_from_slice(b"image/jpeg\0");
        apic_body.push(3);
        apic_body.push(0);
        apic_body.extend_from_slice(jpeg);

        let mut frames = Vec::new();
        frames.extend_from_slice(b"TIPL");
        frames.extend_from_slice(&1u32.to_be_bytes());
        frames.extend_from_slice(&[0, 0, 0]);
        frames.extend_from_slice(b"APIC");
        frames.extend_from_slice(&(apic_body.len() as u32).to_be_bytes());
        frames.extend_from_slice(&[0, 0]);
        frames.extend_from_slice(&apic_body);

        let mut out = Vec::new();
        out.extend_from_slice(b"ID3\x03\x00\x00");
        out.extend_from_slice(&synchsafe(frames.len() as u32));
        out.extend_from_slice(&frames);
        out
    }

    #[test]
    fn cover_fallback_finds_capital_cover_jpg_and_album_art() {
        let root = temp_dir();
        let album = root.join("album");
        let named = root.join("named");
        fs::create_dir_all(&album).unwrap();
        fs::create_dir_all(&named).unwrap();

        let root_track = root.join("loose.mp3");
        fs::write(&root_track, b"not-audio").unwrap();
        fs::write(root.join("random.jpg"), sample_jpeg(64, 64)).unwrap();

        let album_track = album.join("song.mp3");
        fs::write(&album_track, b"not-audio").unwrap();
        fs::write(album.join("Cover.jpg"), sample_jpeg(300, 300)).unwrap();

        let named_track = named.join("song.mp3");
        fs::write(&named_track, b"not-audio").unwrap();
        fs::write(named.join("Bible Of The Beast.jpg"), sample_jpeg(128, 128)).unwrap();

        let cache = CoverCache::new(Some(root.clone()));
        assert!(cache.thumbnail_jpeg(&root_track).is_none());

        let thumb = cache.thumbnail_jpeg(&album_track).unwrap();
        assert_eq!(&thumb[..2], &[0xFF, 0xD8]);
        let decoded = image::load_from_memory(&thumb).unwrap();
        assert!(decoded.width() <= 256 && decoded.height() <= 256);

        let named_thumb = cache.thumbnail_jpeg(&named_track).unwrap();
        assert_eq!(&named_thumb[..2], &[0xFF, 0xD8]);

        // Directory listing is cached for subsequent tracks in the same folder.
        assert_eq!(cache.dir_cover_candidates(&album).len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_embedded_picture_falls_back_to_folder_cover() {
        let root = temp_dir();
        let album = root.join("album");
        fs::create_dir_all(&album).unwrap();

        let flac = album.join("track.flac");
        fs::write(&flac, minimal_flac_with_picture(b"corrupt-image-data")).unwrap();
        fs::write(album.join("cover.jpg"), sample_jpeg(120, 120)).unwrap();

        let cache = CoverCache::new(Some(root.clone()));
        let thumb = cache.thumbnail_jpeg(&flac).unwrap();
        assert_eq!(&thumb[..2], &[0xFF, 0xD8]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn short_tipl_frame_still_yields_apic() {
        let root = temp_dir();
        let path = root.join("erdling.mp3");
        let jpeg = sample_jpeg(24, 16);
        fs::write(&path, id3v23_short_tipl_with_apic(&jpeg)).unwrap();

        let best_attempt =
            Probe::open(&path).unwrap().options(ParseOptions::new().read_properties(false)).read();
        assert!(best_attempt.is_err());

        let bytes = cover_bytes(&path).unwrap();
        assert_eq!(bytes, jpeg);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn flac_application_block_id3_bytes_still_yield_picture() {
        let root = temp_dir();
        let path = root.join("believe.flac");
        let jpeg = sample_jpeg(20, 12);
        let bytes = flac_with_false_id3_before_picture(&jpeg);
        assert!(bytes.len() < 1024);
        assert!(bytes.windows(3).any(|window| window == b"ID3"));
        fs::write(&path, &bytes).unwrap();

        let best_attempt = Probe::open(&path).unwrap().read();
        assert!(best_attempt.is_err());

        assert_eq!(cover_bytes(&path).as_deref(), Some(jpeg.as_slice()));

        let mut prefixed = b"JUNK".to_vec();
        prefixed.extend_from_slice(b"ID3\x03\x00\x00\x00\x00\x00\x00");
        prefixed.extend_from_slice(&minimal_flac_with_picture(&jpeg));
        let prefixed_path = root.join("prefixed.flac");
        fs::write(&prefixed_path, &prefixed).unwrap();
        assert_eq!(cover_bytes(&prefixed_path).as_deref(), Some(jpeg.as_slice()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cover_fallback_reads_scans_and_skips_unrelated_dirs() {
        let root = temp_dir();
        let album = root.join("Freundschaft");
        let scans = album.join("Scans");
        let photos = album.join("Photos");
        fs::create_dir_all(&scans).unwrap();
        fs::create_dir_all(&photos).unwrap();
        let track = album.join("Wanderlust.flac");
        fs::write(&track, b"not-audio").unwrap();
        fs::write(scans.join("002.jpg"), sample_jpeg(8, 8)).unwrap();
        fs::write(scans.join("001.jpg"), sample_jpeg(32, 32)).unwrap();
        fs::write(photos.join("001.jpg"), sample_jpeg(4, 4)).unwrap();

        let cache = CoverCache::new(Some(root.clone()));
        let thumb = cache.thumbnail_jpeg(&track).unwrap();
        let decoded = image::load_from_memory(&thumb).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (32, 32));

        fs::write(scans.join("Digi Front.jpg"), sample_jpeg(40, 20)).unwrap();
        let cache = CoverCache::new(Some(root.clone()));
        let thumb = cache.thumbnail_jpeg(&track).unwrap();
        let decoded = image::load_from_memory(&thumb).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (40, 20));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tiff_cover_decodes_and_deduplicates() {
        let tiff = sample_tiff(300, 300);
        let cache = CoverCache::new(None);
        let first = cache.encode_thumb_cached(&tiff).unwrap();
        assert_eq!(&first[..2], &[0xFF, 0xD8]);
        let img = image::load_from_memory(&first).unwrap();
        assert!(img.width() <= 256 && img.height() <= 256);
        let second = cache.encode_thumb_cached(&tiff).unwrap();
        assert_eq!(first, second);
        let guard = cache.decoded.lock().unwrap();
        assert_eq!(guard.len(), 1);
    }

    #[test]
    fn delete_playlist_removes_m3u() {
        let root = temp_dir();
        let playlist = create_playlist(&root, "TempMix").unwrap();
        assert!(playlist.path.is_file());
        delete_playlist(&playlist).unwrap();
        assert!(!playlist.path.exists());
        // Deleting an already-missing file succeeds.
        delete_playlist(&playlist).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    fn sample_png(w: u32, h: u32) -> Vec<u8> {
        use image::ImageEncoder;
        let img = image::RgbaImage::from_fn(w, h, |x, y| {
            image::Rgba([(x * 16) as u8, (y * 16) as u8, 200, 255])
        });
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        enc.write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8).unwrap();
        out
    }

    fn minimal_flac() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"fLaC");
        out.extend_from_slice(&[0x80, 0x00, 0x00, 34]);
        let mut streaminfo = [0u8; 34];
        streaminfo[10] = 0x0A;
        streaminfo[11] = 0xC4;
        streaminfo[12] = 0x42;
        streaminfo[13] = 0xF0;
        out.extend_from_slice(&streaminfo);
        out
    }

    #[test]
    fn write_and_read_track_metadata_roundtrip_with_cover() {
        let root = temp_dir();
        let flac = root.join("sample.flac");
        fs::write(&flac, minimal_flac()).unwrap();
        let png = sample_png(16, 16);

        let meta = TrackMetadata {
            title: "Midnight Signal".into(),
            artist: "KaltVox Artist".into(),
            album_artist: "Various".into(),
            album: "Night Shift".into(),
            year: "2026".into(),
            track_number: "3".into(),
            track_total: "12".into(),
            disc_number: "1".into(),
            disc_total: "2".into(),
            genre: "Electronic".into(),
            comment: "Edited in test".into(),
            composer: "Composer Name".into(),
            original_artist: "Orig Artist".into(),
            copyright: "2026 Test".into(),
        };

        let updated = write_track_metadata(&flac, &meta, &CoverEdit::Replace(png.clone())).unwrap();
        assert_eq!(updated.title, "Midnight Signal");
        assert_eq!(updated.artist, "KaltVox Artist");
        assert_eq!(updated.album, "Night Shift");

        let loaded = read_track_metadata(&flac).unwrap();
        // lofty 0.26 maps ItemKey::OriginalArtist only to ID3v2 (TOPE), not VorbisComments.
        let mut expected = meta.clone();
        expected.original_artist.clear();
        assert_eq!(loaded.meta, expected);
        assert_eq!(loaded.embedded_cover.as_deref(), Some(png.as_slice()));
        assert_eq!(loaded.format_label, "FLAC");

        write_track_metadata(&flac, &meta, &CoverEdit::Remove).unwrap();
        let after_remove = read_track_metadata(&flac).unwrap();
        assert!(after_remove.embedded_cover.is_none());
        assert_eq!(after_remove.meta.title, "Midnight Signal");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn sibling_audio_cover_fallback_applies_only_in_subfolders() {
        let root = temp_dir();
        let album = root.join("Olympia");
        fs::create_dir_all(&album).unwrap();

        let jpeg = sample_jpeg(64, 64);

        let with_cover = album.join("Feuerwasser.flac");
        let without_cover = album.join("Goldmarie.flac");
        fs::write(&with_cover, minimal_flac_with_picture(&jpeg)).unwrap();
        fs::write(&without_cover, minimal_flac()).unwrap();

        let loose_with_cover = root.join("loose_with.flac");
        let loose_without_cover = root.join("loose_without.flac");
        fs::write(&loose_with_cover, minimal_flac_with_picture(&jpeg)).unwrap();
        fs::write(&loose_without_cover, minimal_flac()).unwrap();

        let cache = CoverCache::new(Some(root.clone()));
        assert!(cache.thumbnail_jpeg(&without_cover).is_some());
        assert!(cache.thumbnail_jpeg(&with_cover).is_some());
        assert!(cache.thumbnail_jpeg(&loose_with_cover).is_some());
        assert!(cache.thumbnail_jpeg(&loose_without_cover).is_none());

        let _ = fs::remove_dir_all(&root);
    }
}
