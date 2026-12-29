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
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::probe::Probe;
use lofty::tag::Accessor;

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
        .and_then(|probe| probe.options(ParseOptions::new().read_cover_art(false)).read())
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
}

impl CoverCache {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self {
            root,
            decoded: Mutex::new(HashMap::new()),
            dir_covers: Mutex::new(HashMap::new()),
        }
    }

    pub fn thumbnail_jpeg(&self, path: &Path) -> Option<Vec<u8>> {
        if let Some(jpeg) = self.embedded_thumbnail(path) {
            return Some(jpeg);
        }
        let dir = path.parent()?;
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
        None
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

fn embedded_picture_candidates(path: &Path) -> Vec<Vec<u8>> {
    let options = ParseOptions::new().read_properties(false);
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

fn discover_dir_covers(dir: &Path, root: Option<&Path>) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let is_root = root == Some(dir);
    let mut found: Vec<(u8, String, PathBuf)> = Vec::new();
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_image = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| IMAGE_EXT.iter().any(|ext| ext.eq_ignore_ascii_case(e)));
        if !is_image {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
        let rank = match stem.as_str() {
            "cover" | "front" => 0,
            "folder" | "album" | "albumart" | "albumartsmall" | "artwork" | "art" => 1,
            s if s.contains("cover") || s.contains("front") || s.contains("folder") => 2,
            _ if !is_root => 3,
            _ => continue,
        };
        let lower_name =
            path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
        found.push((rank, lower_name, path));
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.into_iter().map(|(_, _, path)| path).collect()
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

    fn minimal_flac_with_picture(pic_data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"fLaC");
        // STREAMINFO block (type 0, not last, len 34)
        out.extend_from_slice(&[0x00, 0x00, 0x00, 34]);
        let mut streaminfo = [0u8; 34];
        streaminfo[10] = 0x0A; // 44100 Hz (20 bits) | 2ch-1 (3 bits) | 16bps-1 (5 bits)
        streaminfo[11] = 0xC4;
        streaminfo[12] = 0x42;
        streaminfo[13] = 0xF0;
        out.extend_from_slice(&streaminfo);
        // PICTURE block (type 6, last)
        let mime = b"image/jpeg";
        let mut pic = Vec::new();
        pic.extend_from_slice(&3u32.to_be_bytes()); // CoverFront
        pic.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        pic.extend_from_slice(mime);
        pic.extend_from_slice(&0u32.to_be_bytes()); // description len
        pic.extend_from_slice(&0u32.to_be_bytes()); // width
        pic.extend_from_slice(&0u32.to_be_bytes()); // height
        pic.extend_from_slice(&0u32.to_be_bytes()); // depth
        pic.extend_from_slice(&0u32.to_be_bytes()); // colors
        pic.extend_from_slice(&(pic_data.len() as u32).to_be_bytes());
        pic.extend_from_slice(pic_data);
        let len = pic.len() as u32;
        out.push(0x80 | 6);
        out.push(((len >> 16) & 0xFF) as u8);
        out.push(((len >> 8) & 0xFF) as u8);
        out.push((len & 0xFF) as u8);
        out.extend_from_slice(&pic);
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
}
