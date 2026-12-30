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

//! Playback and the music library. Driven by the backend actor thread for the Tauri shell.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::audio::Engine;
use crate::config::{self, Config};
use crate::library::{self, Library, Playlist, Track};
use crate::store::{
    self, CoverHash, LibraryPatch, PlaylistDraft, Store, SyncEvent, ThumbBatchItem, ThumbCommand,
    ThumbEvent, ThumbState,
};

const COVER_CACHE_CAP: usize = 512;

/// Bounded least-recently-used map backed by a `HashMap` and monotonic access stamp.
pub(crate) struct LruMap<K, V> {
    map: HashMap<K, (V, u64)>,
    clock: u64,
    cap: usize,
}

impl<K, V> LruMap<K, V>
where
    K: Eq + Hash + Clone,
{
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            map: HashMap::new(),
            clock: 0,
            cap: cap.max(1),
        }
    }

    pub(crate) fn get(&mut self, key: &K) -> Option<&V> {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;
        if let Some((value, last)) = self.map.get_mut(key) {
            *last = stamp;
            Some(value)
        } else {
            None
        }
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.clock = self.clock.wrapping_add(1);
        let stamp = self.clock;
        if self.map.contains_key(&key) {
            self.map.insert(key, (value, stamp));
            return;
        }
        while self.map.len() >= self.cap {
            if let Some(oldest_key) =
                self.map.iter().min_by_key(|(_, (_, last))| *last).map(|(k, _)| k.clone())
            {
                self.map.remove(&oldest_key);
            } else {
                break;
            }
        }
        self.map.insert(key, (value, stamp));
    }

    pub(crate) fn clear(&mut self) {
        self.map.clear();
        self.clock = 0;
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }
}

pub(crate) enum CachedThumb {
    Pending,
    Missing,
    Ready(CoverHash, Arc<[u8]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistMembership {
    None,
    Some,
    All,
}

struct BootstrapLoaded {
    store: Result<Store, String>,
    library: Option<Library>,
    dir: Option<PathBuf>,
    status: String,
}

pub struct Player {
    pub config: Config,
    engine: Engine,
    engine_inited: bool,
    library: Option<Library>,
    library_generation: u64,
    store: Option<Store>,
    boot_rx: Option<Receiver<BootstrapLoaded>>,
    boot_join: Option<JoinHandle<()>>,
    scan: Option<Receiver<SyncEvent>>,
    scan_join: Option<JoinHandle<()>>,
    scan_progress: Option<(usize, usize)>,
    library_ready: bool,
    notify: Arc<dyn Fn() + Send + Sync>,
    thumb_cmd: Option<Sender<ThumbCommand>>,
    thumb_rx: Option<Receiver<ThumbEvent>>,
    thumb_join: Option<JoinHandle<()>>,
    track_cover_hash: HashMap<String, Option<CoverHash>>,
    cover_bytes: LruMap<CoverHash, Arc<[u8]>>,
    thumb_pending: HashSet<String>,
    frame_requests: Vec<PathBuf>,
    frame_request_set: HashSet<String>,
    last_prioritized: HashSet<String>,
    cover_generation: u64,
    invalidated_covers: Vec<String>,
    ready_covers: Vec<String>,
    selected: Option<usize>,
    sidebar: Vec<usize>,
    play_origin: Vec<usize>,
    playing_index: Option<usize>,
    playing: bool,
    heard: bool,
    started: Instant,
    pub status: String,
}

impl Player {
    pub fn new(config: Config) -> Self {
        let engine = Engine::open();
        engine.set_volume(config.volume);
        let status = engine.error.clone().unwrap_or_default();
        Self::with_engine(config, engine, true, false, status)
    }

    pub fn new_deferred(config: Config, viz: Arc<crate::audio::Viz>) -> Self {
        let engine = Engine::uninitialized(viz);
        let library_ready =
            config.music_dir.is_none() && crate::backend::donut_test_mode().is_empty();
        Self::with_engine(config, engine, false, library_ready, String::new())
    }

    fn with_engine(
        config: Config,
        engine: Engine,
        engine_inited: bool,
        library_ready: bool,
        status: String,
    ) -> Self {
        Self {
            config,
            engine,
            engine_inited,
            library: None,
            library_generation: 0,
            store: None,
            boot_rx: None,
            boot_join: None,
            scan: None,
            scan_join: None,
            scan_progress: None,
            library_ready,
            notify: Arc::new(|| {}),
            thumb_cmd: None,
            thumb_rx: None,
            thumb_join: None,
            track_cover_hash: HashMap::new(),
            cover_bytes: LruMap::new(COVER_CACHE_CAP),
            thumb_pending: HashSet::new(),
            frame_requests: Vec::new(),
            frame_request_set: HashSet::new(),
            last_prioritized: HashSet::new(),
            cover_generation: 0,
            invalidated_covers: Vec::new(),
            ready_covers: Vec::new(),
            selected: None,
            sidebar: Vec::new(),
            play_origin: Vec::new(),
            playing_index: None,
            playing: false,
            heard: false,
            started: Instant::now(),
            status,
        }
    }

    pub(crate) fn ensure_engine(&mut self) {
        if self.engine_inited {
            return;
        }
        self.engine.init_device();
        self.engine.set_volume(self.config.volume);
        if self.status.is_empty() {
            if let Some(err) = &self.engine.error {
                self.status = err.clone();
            }
        }
        self.engine_inited = true;
    }

    pub fn set_notify(&mut self, notify: Arc<dyn Fn() + Send + Sync>) {
        self.notify = notify;
    }

    fn stop_boot_worker(&mut self) {
        self.boot_rx = None;
        if let Some(handle) = self.boot_join.take() {
            let _ = handle.join();
        }
    }

    pub fn bootstrap_async(&mut self) {
        self.stop_boot_worker();
        let dir = self.config.music_dir.clone();
        let db_path = config::database_path();
        let notify = Arc::clone(&self.notify);
        let (tx, rx) = mpsc::channel();
        self.boot_rx = Some(rx);
        self.library_ready = dir.is_none();
        self.boot_join = Some(std::thread::spawn(move || {
            let mut status = String::new();
            let mut library = None;
            let store = Store::open(&db_path);
            if let Ok(store_ref) = store.as_ref() {
                if let Some(dir_ref) = dir.as_ref() {
                    match store_ref.music_dir() {
                        Ok(Some(saved)) if saved != *dir_ref => {
                            if let Err(error) = store_ref.clear_library() {
                                status = error;
                            }
                        }
                        Ok(_) => {}
                        Err(error) => status = error,
                    }
                    match store_ref.load(dir_ref) {
                        Ok(lib) => library = Some(lib),
                        Err(error) => status = error,
                    }
                }
            }
            let _ = tx.send(BootstrapLoaded {
                store,
                library,
                dir,
                status,
            });
            notify();
        }));
    }

    pub fn bootstrap(&mut self) {
        match Store::open(&config::database_path()) {
            Ok(store) => {
                if let Some(dir) = self.config.music_dir.clone() {
                    match store.music_dir() {
                        Ok(Some(saved)) if saved != dir => {
                            if let Err(error) = store.clear_library() {
                                self.status = error;
                            }
                        }
                        Ok(_) => {}
                        Err(error) => self.status = error,
                    }
                    match store.load(&dir) {
                        Ok(lib) => {
                            self.library = Some(lib);
                            self.library_generation = self.library_generation.wrapping_add(1);
                            self.restore_selection();
                        }
                        Err(error) => self.status = error,
                    }
                    self.store = Some(store);
                    self.start_diff(dir);
                } else {
                    self.store = Some(store);
                    self.library_ready = true;
                }
            }
            Err(error) => {
                self.status = error;
                self.library_ready = true;
            }
        }
    }

    fn stop_scan_worker(&mut self) {
        self.scan = None;
        if let Some(handle) = self.scan_join.take() {
            let _ = handle.join();
        }
    }

    fn restart_thumb_worker(&mut self, dir: Option<PathBuf>) {
        self.track_cover_hash.clear();
        self.cover_bytes.clear();
        self.thumb_pending.clear();
        self.frame_requests.clear();
        self.frame_request_set.clear();
        self.last_prioritized.clear();
        self.invalidated_covers.clear();
        self.ready_covers.clear();
        self.cover_generation = self.cover_generation.wrapping_add(1);
        self.thumb_cmd = None;
        self.thumb_rx = None;
        if let Some(handle) = self.thumb_join.take() {
            let _ = handle.join();
        }
        if let (Some(dir), Some(store)) = (dir, self.store.clone()) {
            let (cmd_tx, cmd_rx) = mpsc::channel();
            let (evt_tx, evt_rx) = mpsc::channel();
            let handle =
                store::spawn_thumb_worker(dir, store, cmd_rx, evt_tx, Arc::clone(&self.notify));
            self.thumb_cmd = Some(cmd_tx);
            self.thumb_rx = Some(evt_rx);
            self.thumb_join = Some(handle);
        }
    }

    pub fn start_diff(&mut self, dir: PathBuf) {
        if self.library.is_none() {
            self.library = Some(Library {
                root: dir.clone(),
                tracks: Vec::new(),
                playlists: Vec::new(),
            });
            self.library_generation = self.library_generation.wrapping_add(1);
        }
        self.library_ready = false;
        self.scan_progress = None;
        self.stop_scan_worker();
        self.restart_thumb_worker(Some(dir.clone()));
        let Some(store) = self.store.clone() else {
            self.library_ready = true;
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        let notify = Arc::clone(&self.notify);
        self.scan_join =
            Some(std::thread::spawn(move || store::sync_directory(&dir, store, tx, notify)));
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        let mut boot_loaded = None;
        let mut boot_disconnected = false;
        if let Some(rx) = self.boot_rx.as_ref() {
            match rx.try_recv() {
                Ok(loaded) => boot_loaded = Some(loaded),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => boot_disconnected = true,
            }
        }
        if let Some(loaded) = boot_loaded {
            self.stop_boot_worker();
            if !loaded.status.is_empty() {
                self.status = loaded.status;
            }
            match loaded.store {
                Ok(store) => {
                    self.store = Some(store);
                    if let Some(lib) = loaded.library {
                        self.library = Some(lib);
                        self.library_generation = self.library_generation.wrapping_add(1);
                        self.restore_selection();
                    }
                    if let Some(dir) = loaded.dir {
                        self.start_diff(dir);
                    } else {
                        self.library_ready = true;
                    }
                }
                Err(error) => {
                    self.status = error;
                    self.library_ready = true;
                }
            }
            changed = true;
        } else if boot_disconnected {
            self.stop_boot_worker();
            self.library_ready = true;
            changed = true;
        }
        let mut done = false;
        let mut patches = Vec::new();
        let mut backfill = Vec::new();
        if let Some(rx) = self.scan.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(SyncEvent::Patch(patch)) => patches.push(patch),
                    Ok(SyncEvent::Progress(done, total)) => {
                        self.scan_progress = Some((done, total));
                        changed = true;
                    }
                    Ok(SyncEvent::Ready(missing)) => {
                        self.library_ready = true;
                        self.scan_progress = None;
                        if !missing.is_empty() {
                            backfill.push(missing);
                        }
                        changed = true;
                    }
                    Ok(SyncEvent::Done) => {
                        done = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.status = crate::i18n::tr(
                            crate::i18n::resolve_lang(self.config.language.as_deref()),
                            "status_sync_stopped",
                        )
                        .to_string();
                        done = true;
                        break;
                    }
                }
            }
        }
        for missing in backfill {
            if let Some(tx) = &self.thumb_cmd {
                let _ = tx.send(ThumbCommand::Backfill(missing));
            }
        }
        if let Some(rx) = self.thumb_rx.as_ref() {
            loop {
                match rx.try_recv() {
                    Ok(ThumbEvent {
                        path,
                        hash,
                        jpeg,
                    }) => {
                        match (hash, jpeg) {
                            (Some(h), Some(bytes)) => {
                                self.cover_bytes.insert(h, bytes);
                                self.track_cover_hash.insert(path.clone(), Some(h));
                            }
                            _ => {
                                self.track_cover_hash.insert(path.clone(), None);
                            }
                        }
                        self.thumb_pending.remove(&path);
                        self.last_prioritized.remove(&path);
                        self.ready_covers.push(path);
                        changed = true;
                    }
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        for patch in patches {
            self.apply_patch(patch);
            changed = true;
        }
        if done {
            self.scan = None;
            if let Some(handle) = self.scan_join.take() {
                let _ = handle.join();
            }
            self.scan_progress = None;
            self.library_ready = true;
            if self.status == "Scanning…" {
                self.status.clear();
            }
            changed = true;
        }
        if self.tick_playback() {
            changed = true;
        }
        changed
    }

    pub(crate) fn library(&self) -> Option<&Library> {
        self.library.as_ref()
    }

    pub(crate) fn library_generation(&self) -> u64 {
        self.library_generation
    }

    pub(crate) fn sidebar(&self) -> &[usize] {
        &self.sidebar
    }

    pub(crate) fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub(crate) fn playing_index(&self) -> Option<usize> {
        self.playing_index
    }

    pub(crate) fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    pub(crate) fn library_ready(&self) -> bool {
        self.library_ready
    }

    pub(crate) fn scan_progress(&self) -> Option<(usize, usize)> {
        self.scan_progress
    }

    pub(crate) fn request_thumb(&mut self, path: &Path) {
        let key = path.to_string_lossy().into_owned();
        if let Some(entry) = self.track_cover_hash.get(&key) {
            if let Some(hash) = entry {
                if self.cover_bytes.get(hash).is_some() {
                    return;
                }
            } else {
                return;
            }
        }
        if self.frame_request_set.insert(key) {
            self.frame_requests.push(path.to_path_buf());
        }
    }

    pub(crate) fn flush_thumb_requests(&mut self) {
        if self.frame_requests.is_empty() {
            return;
        }
        let batch: Vec<PathBuf> = self
            .frame_requests
            .drain(..)
            .filter(|path| {
                let key = path.to_string_lossy();
                match self.track_cover_hash.get(key.as_ref()) {
                    Some(None) => false,
                    Some(Some(hash)) => self.cover_bytes.get(hash).is_none(),
                    None => true,
                }
            })
            .collect();
        self.frame_request_set.clear();
        if batch.is_empty() {
            return;
        }
        let keys: HashSet<String> =
            batch.iter().map(|path| path.to_string_lossy().into_owned()).collect();
        let has_new = keys.iter().any(|key| !self.last_prioritized.contains(key));
        if has_new {
            self.last_prioritized = keys;
            if let Some(tx) = &self.thumb_cmd {
                let _ = tx.send(ThumbCommand::Prioritize(batch));
            }
        }
    }

    pub(crate) fn prefetch_thumbnails(&mut self, paths: &[&Path]) {
        if paths.is_empty() {
            return;
        }
        let Some(store) = self.store.clone() else {
            return;
        };
        let mut seen = HashSet::new();
        let mut query: Vec<(String, &Path)> = Vec::new();
        for &path in paths {
            let key = path.to_string_lossy().into_owned();
            if let Some(entry) = self.track_cover_hash.get(&key) {
                match entry {
                    None => continue,
                    Some(hash) => {
                        if self.cover_bytes.get(hash).is_some() {
                            continue;
                        }
                    }
                }
            }
            if self.thumb_pending.contains(&key) {
                continue;
            }
            if seen.insert(key.clone()) {
                query.push((key, path));
            }
        }
        if query.is_empty() {
            return;
        }
        let path_refs: Vec<&Path> = query.iter().map(|(_, p)| *p).collect();
        let Ok(items) = store.thumbs_batch(&path_refs) else {
            return;
        };
        for ((key, path), item) in query.into_iter().zip(items) {
            match item {
                ThumbBatchItem::Ready(hash, arc) => {
                    self.cover_bytes.insert(hash, arc);
                    self.track_cover_hash.insert(key, Some(hash));
                }
                ThumbBatchItem::Missing => {
                    self.track_cover_hash.insert(key, None);
                }
                ThumbBatchItem::Pending => {
                    self.thumb_pending.insert(key);
                    self.request_thumb(path);
                }
            }
        }
    }

    pub(crate) fn thumbnail(&mut self, path: &Path) -> CachedThumb {
        let key = path.to_string_lossy().into_owned();
        if let Some(cached) = self.track_cover_hash.get(&key).copied() {
            match cached {
                None => return CachedThumb::Missing,
                Some(hash) => {
                    if let Some(bytes) = self.cover_bytes.get(&hash) {
                        return CachedThumb::Ready(hash, Arc::clone(bytes));
                    }
                }
            }
        }
        if self.thumb_pending.contains(&key) {
            return CachedThumb::Pending;
        }
        let (hash, state) = self
            .store
            .as_ref()
            .and_then(|store| store.thumb_with_hash(path).ok())
            .unwrap_or((None, ThumbState::Pending));
        match (hash, state) {
            (Some(h), ThumbState::Ready(bytes)) => {
                let arc: Arc<[u8]> = Arc::from(bytes);
                self.cover_bytes.insert(h, Arc::clone(&arc));
                self.track_cover_hash.insert(key, Some(h));
                CachedThumb::Ready(h, arc)
            }
            (_, ThumbState::Missing) => {
                self.track_cover_hash.insert(key, None);
                CachedThumb::Missing
            }
            _ => {
                self.thumb_pending.insert(key);
                CachedThumb::Pending
            }
        }
    }

    pub(crate) fn cover_generation(&self) -> u64 {
        self.cover_generation
    }

    pub(crate) fn take_invalidated_covers(&mut self) -> Vec<String> {
        std::mem::take(&mut self.invalidated_covers)
    }

    pub(crate) fn take_ready_covers(&mut self) -> Vec<String> {
        std::mem::take(&mut self.ready_covers)
    }

    pub(crate) fn viz(&self) -> Arc<crate::audio::Viz> {
        self.engine.viz()
    }

    pub(crate) fn cover_for_track_index(&mut self, index: usize) -> Option<(PathBuf, CachedThumb)> {
        let path = self.library.as_ref()?.tracks.get(index)?.path.clone();
        let result = self.thumbnail(&path);
        if matches!(result, CachedThumb::Pending) {
            self.request_thumb(&path);
            self.flush_thumb_requests();
        }
        Some((path, result))
    }

    pub(crate) fn play_library_track(&mut self, index: usize) {
        let Some(lib) = self.library.as_ref() else {
            return;
        };
        let Some(track) = lib.tracks.get(index) else {
            return;
        };
        let target_artist = track.artist.as_str();
        let target_album = track.album.as_str();
        let indices: Vec<usize> = lib
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, item)| item.artist == target_artist && item.album == target_album)
            .map(|(idx, _)| idx)
            .collect();
        self.play_indices(&indices, index);
    }

    pub(crate) fn save_window_and_config_for_style(
        &mut self,
        neo: bool,
        width: Option<f32>,
        height: Option<f32>,
    ) {
        if let (Some(w), Some(h)) = (width, height) {
            self.remember_window_for_style(neo, w, h);
        }
        self.save();
    }

    pub(crate) fn save_window_and_config(&mut self, width: Option<f32>, height: Option<f32>) {
        self.save_window_and_config_for_style(false, width, height);
    }

    pub(crate) fn is_playing(&self) -> bool {
        self.playing && !self.engine.is_paused() && !self.engine.empty()
    }

    pub(crate) fn levels(&self) -> [f32; crate::audio::BANDS] {
        self.engine.viz().levels()
    }

    pub(crate) fn timeline(&self) -> (f64, f64) {
        let dur = self.current_track().map(|track| track.duration.as_secs_f64()).unwrap_or(0.0);
        let pos = self.engine.position().as_secs_f64().min(if dur > 0.0 {
            dur
        } else {
            f64::MAX
        });
        (pos, dur)
    }

    pub(crate) fn current_track(&self) -> Option<&Track> {
        let index = self.playing_index?;
        self.library.as_ref()?.tracks.get(index)
    }

    pub(crate) fn queue_name(&self) -> String {
        if let Some(index) = self.selected {
            if let Some(name) = self
                .library
                .as_ref()
                .and_then(|lib| lib.playlists.get(index))
                .map(|list| list.name.clone())
            {
                return name;
            }
        }
        "Library".into()
    }

    pub(crate) fn notice(&self) -> String {
        if let Some(error) = &self.config.load_error {
            return error.clone();
        }
        if !self.status.is_empty() {
            return self.status.clone();
        }
        self.engine.error.clone().unwrap_or_default()
    }

    pub(crate) fn set_music_dir(&mut self, music: &str) {
        let music = music.trim();
        let new_music = if music.is_empty() {
            None
        } else {
            Some(PathBuf::from(music))
        };
        let changed = new_music != self.config.music_dir;
        self.config.music_dir = new_music.clone();
        if let Err(error) = self.config.save() {
            self.status = error;
        }
        if !changed {
            return;
        }
        self.stop_boot_worker();
        if let Some(dir) = new_music {
            if self.store.is_none() {
                self.store = Store::open(&config::database_path()).ok();
            }
            if let Some(store) = &self.store {
                if let Err(error) = store.clear_library().and_then(|_| store.set_music_dir(&dir)) {
                    self.status = error;
                }
            }
            self.library = Some(Library {
                root: dir.clone(),
                tracks: Vec::new(),
                playlists: Vec::new(),
            });
            self.library_generation = self.library_generation.wrapping_add(1);
            self.selected = None;
            self.sidebar.clear();
            self.play_origin.clear();
            self.playing_index = None;
            self.start_diff(dir);
        } else {
            self.engine.stop();
            self.playing = false;
            self.library = None;
            self.library_generation = self.library_generation.wrapping_add(1);
            self.sidebar.clear();
            self.play_origin.clear();
            self.playing_index = None;
            self.selected = None;
            self.stop_scan_worker();
            self.scan_progress = None;
            self.restart_thumb_worker(None);
            self.library_ready = true;
            self.status.clear();
        }
    }

    pub(crate) fn preview_volume(&mut self, volume: f32) {
        self.config.volume = volume.clamp(0.0, 1.0);
        self.engine.set_volume(self.config.volume);
    }

    pub(crate) fn commit_volume(&mut self) {
        if let Err(error) = self.config.save() {
            self.status = error;
        }
    }

    pub(crate) fn set_thumb_size(&mut self, size: f32) {
        self.config.thumb_size = size.clamp(20.0, 96.0);
    }

    pub(crate) fn set_thumb_blur(&mut self, blur: f32) {
        self.config.thumb_blur = blur.clamp(0.0, 8.0);
    }

    pub(crate) fn commit_settings(&mut self) {
        if let Err(error) = self.config.save() {
            self.status = error;
        }
    }

    pub(crate) fn set_language(&mut self, language: Option<String>) {
        self.config.language = language.and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
                None
            } else {
                crate::i18n::parse_locale(trimmed).map(ToOwned::to_owned)
            }
        });
        crate::i18n::set_active_lang(self.config.language.as_deref());
    }

    pub(crate) fn set_accent_color(&mut self, accent: Option<String>) {
        self.config.accent_color = accent.and_then(|raw| config::normalize_accent_color(&raw));
    }

    pub(crate) fn set_discord_rpc(&mut self, enabled: bool) {
        self.config.discord_rpc = enabled;
    }

    pub(crate) fn discord_view(&mut self) -> crate::discord::View {
        let playing = self.playing;
        let audible = self.is_playing();
        let (position_secs, _) = self.timeline();
        let (title, artist, album, has_track) = match self.current_track() {
            Some(item) => {
                let title = if item.title.trim().is_empty() {
                    item.path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .unwrap_or("KaltVox")
                        .to_string()
                } else {
                    item.title.clone()
                };
                (title, item.artist.clone(), item.album.clone(), true)
            }
            None => (String::new(), String::new(), String::new(), false),
        };
        let (cover_key, cover_jpeg) = match self.current_track() {
            Some(item) => {
                let path = item.path.clone();
                let queued = self.thumb_pending.contains(path.to_string_lossy().as_ref());
                match self.thumbnail(&path) {
                    CachedThumb::Ready(hash, bytes) => (cover_key_hex(&hash), Some(bytes)),
                    CachedThumb::Pending => {
                        if !queued {
                            self.request_thumb(&path);
                            self.flush_thumb_requests();
                        }
                        ("pending".to_string(), None)
                    }
                    CachedThumb::Missing => (String::new(), None),
                }
            }
            None => (String::new(), None),
        };
        crate::discord::View {
            enabled: self.config.discord_rpc,
            active: playing && has_track,
            paused: playing && !audible,
            title,
            artist,
            album,
            position_secs,
            cover_key,
            cover_jpeg,
        }
    }

    pub(crate) fn delete_database(&mut self) {
        self.engine.stop();
        self.playing = false;
        self.heard = false;
        self.playing_index = None;
        self.play_origin.clear();
        self.sidebar.clear();
        self.selected = None;
        self.stop_boot_worker();
        self.stop_scan_worker();
        self.scan_progress = None;
        self.restart_thumb_worker(None);
        self.store = None;
        self.library = None;
        self.library_generation = self.library_generation.wrapping_add(1);

        let db_path = config::database_path();
        if let Err(error) = delete_database_files(&db_path) {
            self.status = error;
            self.library_ready = true;
            return;
        }
        match Store::open(&db_path) {
            Ok(store) => {
                self.store = Some(store);
                self.status.clear();
                if let Some(dir) = self.config.music_dir.clone() {
                    self.start_diff(dir);
                } else {
                    self.library_ready = true;
                }
            }
            Err(error) => {
                self.status = error;
                self.library_ready = true;
            }
        }
    }

    pub(crate) fn select_playlist(&mut self, index: Option<usize>) {
        self.selected = index.filter(|index| {
            self.library.as_ref().is_some_and(|lib| lib.playlists.get(*index).is_some())
        });
        self.config.last_playlist = self.library.as_ref().and_then(|lib| {
            self.selected.and_then(|index| lib.playlists.get(index).map(|list| list.name.clone()))
        });
        if let Err(error) = self.config.save() {
            self.status = error;
        }
        self.sync_sidebar();
    }

    pub(crate) fn create_playlist(&mut self, name: &str) {
        let Some(lib) = self.library.as_mut() else {
            self.status = crate::i18n::tr(
                crate::i18n::resolve_lang(self.config.language.as_deref()),
                "status_choose_music_folder",
            )
            .to_string();
            return;
        };
        let created = match library::create_playlist(&lib.root, name) {
            Ok(list) => {
                let path = list.path.clone();
                lib.playlists.push(list);
                lib.playlists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                Ok(path)
            }
            Err(error) => Err(error),
        };
        match created {
            Ok(path) => {
                let index = self
                    .library
                    .as_ref()
                    .and_then(|lib| lib.playlists.iter().position(|list| list.path == path));
                self.status.clear();
                self.persist_playlists();
                self.select_playlist(index);
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn add_playing(&mut self) {
        let Some(track) = self.playing_index else {
            self.status = crate::i18n::tr(
                crate::i18n::resolve_lang(self.config.language.as_deref()),
                "status_nothing_playing",
            )
            .to_string();
            return;
        };
        let Some(index) = self.selected else {
            self.status = crate::i18n::tr(
                crate::i18n::resolve_lang(self.config.language.as_deref()),
                "status_select_playlist_first",
            )
            .to_string();
            return;
        };
        let saved = {
            let Some(lib) = self.library.as_mut() else {
                return;
            };
            if lib.playlists.get(index).is_none() {
                return;
            }
            if !lib.playlists[index].entries.contains(&track) {
                lib.playlists[index].entries.push(track);
            }
            library::write_playlist(&lib.root, &lib.playlists[index], &lib.tracks)
        };
        match saved {
            Ok(()) => {
                self.status.clear();
                self.persist_playlists();
                self.sync_sidebar();
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn playlist_membership(
        &self,
        playlist_index: usize,
        track_indices: &[usize],
    ) -> PlaylistMembership {
        let Some(list) = self.library.as_ref().and_then(|lib| lib.playlists.get(playlist_index))
        else {
            return PlaylistMembership::None;
        };
        let mut unique = HashSet::new();
        let mut matched = 0usize;
        for &idx in track_indices {
            if unique.insert(idx) && list.entries.contains(&idx) {
                matched += 1;
            }
        }
        if unique.is_empty() || matched == 0 {
            PlaylistMembership::None
        } else if matched == unique.len() {
            PlaylistMembership::All
        } else {
            PlaylistMembership::Some
        }
    }

    pub(crate) fn add_tracks_to_playlist(
        &mut self,
        playlist_index: usize,
        track_indices: &[usize],
    ) {
        let saved = {
            let Some(lib) = self.library.as_mut() else {
                return;
            };
            let track_count = lib.tracks.len();
            let Some(list) = lib.playlists.get_mut(playlist_index) else {
                return;
            };
            let mut changed = false;
            for &track in track_indices {
                if track < track_count && !list.entries.contains(&track) {
                    list.entries.push(track);
                    changed = true;
                }
            }
            if !changed {
                return;
            }
            library::write_playlist(&lib.root, list, &lib.tracks)
        };
        match saved {
            Ok(()) => {
                self.status.clear();
                self.persist_playlists();
                self.sync_sidebar();
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn remove_tracks_from_playlist(
        &mut self,
        playlist_index: usize,
        track_indices: &[usize],
    ) {
        let remove_set: HashSet<usize> = track_indices.iter().copied().collect();
        if remove_set.is_empty() {
            return;
        }
        let saved = {
            let Some(lib) = self.library.as_mut() else {
                return;
            };
            let Some(list) = lib.playlists.get_mut(playlist_index) else {
                return;
            };
            let before = list.entries.len();
            list.entries.retain(|entry| !remove_set.contains(entry));
            if list.entries.len() == before {
                return;
            }
            library::write_playlist(&lib.root, list, &lib.tracks)
        };
        match saved {
            Ok(()) => {
                self.status.clear();
                self.persist_playlists();
                self.sync_sidebar();
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn toggle_tracks_in_playlist(
        &mut self,
        playlist_index: usize,
        track_indices: &[usize],
    ) {
        if self.playlist_membership(playlist_index, track_indices) == PlaylistMembership::All {
            self.remove_tracks_from_playlist(playlist_index, track_indices);
        } else {
            self.add_tracks_to_playlist(playlist_index, track_indices);
        }
    }

    pub(crate) fn remove_sidebar_rows(&mut self, rows: &[usize]) {
        let Some(index) = self.selected else {
            return;
        };
        let mut sorted = rows.to_vec();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        sorted.dedup();
        if sorted.is_empty() {
            return;
        }
        let saved = {
            let Some(lib) = self.library.as_mut() else {
                return;
            };
            let Some(list) = lib.playlists.get_mut(index) else {
                return;
            };
            let mut removed_any = false;
            for row in sorted {
                if row < list.entries.len() {
                    list.entries.remove(row);
                    removed_any = true;
                }
            }
            if !removed_any {
                return;
            }
            library::write_playlist(&lib.root, list, &lib.tracks)
        };
        match saved {
            Ok(()) => {
                self.status.clear();
                self.persist_playlists();
                self.sync_sidebar();
            }
            Err(error) => self.status = error,
        }
    }

    pub(crate) fn move_sidebar_rows(
        &mut self,
        rows: &[usize],
        insert_before: usize,
    ) -> Option<Vec<usize>> {
        let index = self.selected?;
        let queue_matches_sidebar = self.play_origin == self.sidebar;
        let result = {
            let lib = self.library.as_mut()?;
            let list = lib.playlists.get_mut(index)?;
            let len = list.entries.len();
            if len == 0 {
                return None;
            }
            let mut sorted: Vec<usize> = rows.iter().copied().filter(|&r| r < len).collect();
            sorted.sort_unstable();
            sorted.dedup();
            if sorted.is_empty() {
                return None;
            }
            let insert_before = insert_before.min(len);
            let before_count = sorted.iter().filter(|&&r| r < insert_before).count();
            let dst = insert_before.saturating_sub(before_count);
            let moved_set: HashSet<usize> = sorted.iter().copied().collect();
            let moved: Vec<usize> = sorted.iter().map(|&r| list.entries[r]).collect();
            let mut remaining: Vec<usize> = list
                .entries
                .iter()
                .enumerate()
                .filter(|(i, _)| !moved_set.contains(i))
                .map(|(_, &entry)| entry)
                .collect();
            let dst = dst.min(remaining.len());
            let moved_len = moved.len();
            let mut new_entries = Vec::with_capacity(len);
            new_entries.extend_from_slice(&remaining[..dst]);
            new_entries.extend(moved);
            new_entries.extend(remaining.drain(dst..));
            if new_entries == list.entries {
                return None;
            }
            let previous = std::mem::replace(&mut list.entries, new_entries);
            match library::write_playlist(&lib.root, list, &lib.tracks) {
                Ok(()) => Ok((dst..dst + moved_len).collect::<Vec<_>>()),
                Err(error) => {
                    list.entries = previous;
                    Err(error)
                }
            }
        };
        match result {
            Ok(new_rows) => {
                self.status.clear();
                self.persist_playlists();
                self.sync_sidebar();
                if queue_matches_sidebar {
                    self.play_origin = self.sidebar.clone();
                }
                Some(new_rows)
            }
            Err(error) => {
                self.status = error;
                None
            }
        }
    }

    pub(crate) fn save_track_metadata(
        &mut self,
        track_index: usize,
        meta: &library::TrackMetadata,
        cover: &library::CoverEdit,
    ) -> Result<(), String> {
        let path = self
            .library
            .as_ref()
            .and_then(|lib| lib.tracks.get(track_index))
            .map(|track| track.path.clone())
            .ok_or_else(|| {
                crate::i18n::tr(
                    crate::i18n::resolve_lang(self.config.language.as_deref()),
                    "err_track_not_found",
                )
                .to_string()
            })?;
        let updated = library::write_track_metadata(&path, meta, cover)?;
        let stamp = library::file_stamp(&path)?;
        let new_thumb = match cover {
            library::CoverEdit::Replace(bytes) => {
                library::encode_thumbnail_jpeg(bytes).or_else(|| library::thumbnail_jpeg(&path))
            }
            library::CoverEdit::Remove | library::CoverEdit::Keep => library::thumbnail_jpeg(&path),
        };
        if let Some(store) = &self.store {
            let thumb_bytes = new_thumb.as_deref().unwrap_or(&[]);
            store.upsert_track(&updated, &stamp, Some(thumb_bytes))?;
        }
        if let Some(lib) = self.library.as_mut() {
            if let Some(slot) = lib.tracks.get_mut(track_index) {
                *slot = updated;
            }
        }
        let key = path.to_string_lossy().into_owned();
        if let Some(bytes) = new_thumb {
            let hash = store::cover_fingerprint(&bytes);
            self.cover_bytes.insert(hash, Arc::from(bytes));
            self.track_cover_hash.insert(key.clone(), Some(hash));
        } else {
            self.track_cover_hash.insert(key.clone(), None);
        }
        self.thumb_pending.remove(&key);
        self.last_prioritized.remove(&key);
        self.invalidated_covers.push(key);
        if let Some(tx) = &self.thumb_cmd {
            let _ = tx.send(ThumbCommand::Invalidate(vec![path]));
        }
        self.library_generation = self.library_generation.wrapping_add(1);
        self.status.clear();
        Ok(())
    }

    pub(crate) fn play_playlist(&mut self, playlist_index: usize) {
        self.select_playlist(Some(playlist_index));
        if !self.sidebar.is_empty() {
            self.play_row(0);
        }
    }

    pub(crate) fn delete_playlist(&mut self, playlist_index: usize) -> bool {
        let kept_path = {
            let Some(lib) = self.library.as_mut() else {
                return false;
            };
            let Some(target) = lib.playlists.get(playlist_index) else {
                return false;
            };
            if let Err(error) = library::delete_playlist(target) {
                self.status = error;
                return false;
            }
            let kept = if self.selected == Some(playlist_index) {
                None
            } else {
                self.selected.and_then(|idx| lib.playlists.get(idx).map(|p| p.path.clone()))
            };
            lib.playlists.remove(playlist_index);
            kept
        };
        if let Some(path) = kept_path {
            self.selected = self
                .library
                .as_ref()
                .and_then(|lib| lib.playlists.iter().position(|p| p.path == path));
        } else {
            self.selected = None;
            self.config.last_playlist = None;
            let _ = self.config.save();
        }
        self.status.clear();
        self.persist_playlists();
        self.sync_sidebar();
        true
    }

    fn persist_playlists(&self) {
        let (Some(store), Some(lib)) = (&self.store, &self.library) else {
            return;
        };
        if let Err(error) = store.replace_playlists(&lib.root, &lib.playlists, &lib.tracks) {
            let _ = error;
        }
    }

    fn restore_selection(&mut self) {
        let wanted = self.config.last_playlist.clone();
        self.selected = wanted.and_then(|name| {
            self.library
                .as_ref()
                .and_then(|lib| lib.playlists.iter().position(|list| list.name == name))
        });
        self.sync_sidebar();
    }

    fn apply_patch(&mut self, patch: LibraryPatch) {
        let Some(lib) = self.library.as_mut() else {
            return;
        };
        let playing_path = self
            .playing_index
            .and_then(|index| lib.tracks.get(index).map(|track| track.path.clone()));
        let origin_paths: Vec<PathBuf> = self
            .play_origin
            .iter()
            .filter_map(|index| lib.tracks.get(*index).map(|track| track.path.clone()))
            .collect();
        let selected_name =
            self.selected.and_then(|index| lib.playlists.get(index).map(|list| list.name.clone()));
        let kept_playlists = if patch.playlists.is_none() {
            Some(
                lib.playlists
                    .iter()
                    .map(|list| PlaylistDraft {
                        path: list.path.clone(),
                        name: list.name.clone(),
                        track_paths: list
                            .entries
                            .iter()
                            .filter_map(|index| {
                                lib.tracks.get(*index).map(|track| track.path.clone())
                            })
                            .collect(),
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            None
        };
        if !patch.updated.is_empty() {
            let mut updated_paths = Vec::with_capacity(patch.updated.len());
            for track in &patch.updated {
                let key = track.path.to_string_lossy().into_owned();
                self.track_cover_hash.remove(&key);
                self.thumb_pending.remove(&key);
                self.last_prioritized.remove(&key);
                self.invalidated_covers.push(key);
                updated_paths.push(track.path.clone());
            }
            if let Some(tx) = &self.thumb_cmd {
                let _ = tx.send(ThumbCommand::Invalidate(updated_paths));
            }
        }
        if !patch.removed.is_empty() {
            lib.tracks.retain(|track| !patch.removed.contains(&track.path));
        }
        for track in patch.updated {
            if let Some(existing) = lib.tracks.iter_mut().find(|item| item.path == track.path) {
                *existing = track;
            }
        }
        lib.tracks.extend(patch.added);
        let drafts = patch.playlists.or(kept_playlists);
        if let Some(drafts) = drafts {
            let mut by_path = std::collections::HashMap::new();
            for (index, track) in lib.tracks.iter().enumerate() {
                by_path.insert(track.path.clone(), index);
            }
            lib.playlists = drafts
                .into_iter()
                .map(|draft| Playlist {
                    entries: draft
                        .track_paths
                        .iter()
                        .filter_map(|path| by_path.get(path).copied())
                        .collect(),
                    path: draft.path,
                    name: draft.name,
                })
                .collect();
        }
        self.playing_index =
            playing_path.and_then(|path| lib.tracks.iter().position(|track| track.path == path));
        self.play_origin = origin_paths
            .iter()
            .filter_map(|path| lib.tracks.iter().position(|track| &track.path == path))
            .collect();
        self.selected =
            selected_name.and_then(|name| lib.playlists.iter().position(|list| list.name == name));
        self.library_generation = self.library_generation.wrapping_add(1);
        self.sync_sidebar();
    }

    pub(crate) fn play_row(&mut self, row: usize) {
        if self.sidebar.get(row).is_none() {
            return;
        }
        self.play_origin = self.sidebar.clone();
        self.play_at(row);
    }

    pub(crate) fn play_indices(&mut self, indices: &[usize], track: usize) {
        let Some(row) = indices.iter().position(|index| *index == track) else {
            return;
        };
        self.play_origin = indices.to_vec();
        self.play_at(row);
    }

    pub(crate) fn toggle_play(&mut self) {
        if self.playing && !self.engine.empty() {
            if self.engine.is_paused() {
                self.engine.resume();
            } else {
                self.engine.pause();
            }
            return;
        }
        if self.play_origin.is_empty() {
            self.play_origin = self.sidebar.clone();
        }
        if let Some(pos) = self.origin_pos() {
            self.play_at(pos);
        } else if !self.play_origin.is_empty() {
            self.play_at(0);
        }
    }

    pub(crate) fn next_track(&mut self) {
        let Some(pos) = self.origin_pos() else {
            self.playing = false;
            self.engine.stop();
            return;
        };
        if pos + 1 < self.play_origin.len() {
            self.play_at(pos + 1);
        } else {
            self.playing = false;
            self.heard = false;
            self.engine.stop();
        }
    }

    pub(crate) fn prev_track(&mut self) {
        if self.playing && self.engine.position() > Duration::from_secs(3) {
            self.engine.seek(Duration::ZERO);
            return;
        }
        let Some(pos) = self.origin_pos() else {
            if !self.play_origin.is_empty() {
                self.play_at(0);
            }
            return;
        };
        if pos > 0 {
            self.play_at(pos - 1);
        } else {
            self.engine.seek(Duration::ZERO);
        }
    }

    pub(crate) fn seek_frac(&mut self, frac: f32) {
        let Some(track) = self.current_track() else {
            return;
        };
        let dur = track.duration;
        if dur.is_zero() {
            return;
        }
        self.engine.seek(dur.mul_f32(frac.clamp(0.0, 1.0)));
    }

    pub(crate) fn remember_window_for_style(&mut self, neo: bool, width: f32, height: f32) {
        if width >= 640.0 && height >= 480.0 {
            if neo {
                self.config.neo_window_width = Some(width);
                self.config.neo_window_height = Some(height);
            } else {
                self.config.window_width = width;
                self.config.window_height = height;
            }
        }
    }

    pub fn remember_window(&mut self, width: f32, height: f32) {
        self.remember_window_for_style(false, width, height);
    }

    pub fn save(&self) {
        let _ = self.config.save();
    }

    fn finish_scan(&mut self, lib: Library) {
        let wanted = self.config.last_playlist.clone();
        self.selected =
            wanted.and_then(|name| lib.playlists.iter().position(|list| list.name == name));
        let count = lib.tracks.len();
        self.library = Some(lib);
        self.library_generation = self.library_generation.wrapping_add(1);
        self.sync_sidebar();
        self.status = if count == 0 {
            crate::i18n::tr(
                crate::i18n::resolve_lang(self.config.language.as_deref()),
                "status_no_audio_files",
            )
            .to_string()
        } else {
            String::new()
        };
    }

    fn sync_sidebar(&mut self) {
        let Some(lib) = &self.library else {
            self.sidebar.clear();
            return;
        };
        if let Some(index) = self.selected {
            if let Some(list) = lib.playlists.get(index) {
                self.sidebar = list.entries.clone();
                return;
            }
        }
        self.sidebar = (0..lib.tracks.len()).collect();
    }

    fn tick_playback(&mut self) -> bool {
        if !self.playing {
            return false;
        }
        if self.engine.position() > Duration::from_millis(50) {
            self.heard = true;
        }
        if !self.engine.empty() {
            return false;
        }
        if self.heard {
            self.heard = false;
            self.next_track();
            true
        } else if self.started.elapsed() > Duration::from_millis(700) {
            self.playing = false;
            self.status = crate::i18n::tr(
                crate::i18n::resolve_lang(self.config.language.as_deref()),
                "status_no_audio_produced",
            )
            .to_string();
            true
        } else {
            false
        }
    }

    fn origin_pos(&self) -> Option<usize> {
        let current = self.playing_index?;
        self.play_origin.iter().position(|index| *index == current)
    }

    fn play_at(&mut self, origin_index: usize) {
        let Some(track_index) = self.play_origin.get(origin_index).copied() else {
            return;
        };
        let Some(path) = self
            .library
            .as_ref()
            .and_then(|lib| lib.tracks.get(track_index))
            .map(|track| track.path.clone())
        else {
            return;
        };
        match self.engine.play_file(&path) {
            Ok(()) => {
                self.playing_index = Some(track_index);
                self.playing = true;
                self.heard = false;
                self.started = Instant::now();
                self.engine.set_volume(self.config.volume);
                if self.status
                    == crate::i18n::tr(
                        crate::i18n::resolve_lang(self.config.language.as_deref()),
                        "status_no_audio_produced",
                    )
                {
                    self.status.clear();
                }
            }
            Err(error) => {
                self.playing = false;
                self.status = error;
            }
        }
    }
}

fn cover_key_hex(hash: &CoverHash) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(hash.len() * 2);
    for byte in hash {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn cover_color(key: &str) -> [u8; 3] {
    const COLORS: [[u8; 3]; 8] = [
        [224, 122, 95],
        [230, 177, 90],
        [129, 178, 154],
        [91, 141, 239],
        [155, 126, 222],
        [229, 107, 111],
        [108, 182, 201],
        [196, 164, 132],
    ];
    let mut hash = 2166136261u32;
    for byte in key.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16777619);
    }
    COLORS[(hash as usize) % COLORS.len()]
}

pub(crate) fn delete_database_files(db_path: &Path) -> Result<(), String> {
    let base = db_path.as_os_str();
    let mut wal = std::ffi::OsString::from(base);
    wal.push("-wal");
    let mut shm = std::ffi::OsString::from(base);
    shm.push("-shm");
    for candidate in [db_path.to_path_buf(), PathBuf::from(wal), PathBuf::from(shm)] {
        match std::fs::remove_file(&candidate) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!("cannot remove {}: {error}", candidate.display()));
            }
        }
    }
    Ok(())
}

pub(crate) fn meta_line(track: &Track) -> String {
    let mut parts = Vec::new();
    if let Some(ext) = track.path.extension().and_then(|ext| ext.to_str()) {
        if !ext.is_empty() {
            parts.push(ext.to_uppercase());
        }
    }
    if let Some(bitrate) = track.bitrate {
        parts.push(format!("{bitrate} kbps"));
    }
    if let Some(rate) = track.sample_rate {
        parts.push(format!("{rate} Hz"));
    }
    if let Some(channels) = track.channels {
        parts.push(match channels {
            1 => "Mono".into(),
            2 => "Stereo".into(),
            count => format!("{count} ch"),
        });
    }
    parts.join("  ·  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_music_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "kaltvox-player-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_player(root: &Path) -> Player {
        let cfg = config::parse_overlay(config::DEFAULT_XML).unwrap();
        let mut p = Player::new(cfg);
        let tracks = (0..4)
            .map(|i| Track {
                path: root.join(format!("t{i}.mp3")),
                title: format!("T{i}"),
                artist: "A".into(),
                album: "Al".into(),
                duration: Duration::from_secs(60),
                bitrate: None,
                sample_rate: None,
                channels: None,
            })
            .collect();
        let p0 = library::create_playlist(root, "Alpha").unwrap();
        let p1 = library::create_playlist(root, "Beta").unwrap();
        p.library = Some(Library {
            root: root.to_path_buf(),
            tracks,
            playlists: vec![p0, p1],
        });
        p
    }

    #[test]
    fn playlist_membership_toggle_remove_and_delete() {
        let root = temp_music_dir();
        let mut p = make_player(&root);

        assert_eq!(p.playlist_membership(0, &[0, 1]), PlaylistMembership::None);
        p.add_tracks_to_playlist(0, &[0, 2]);
        assert_eq!(p.playlist_membership(0, &[0, 2]), PlaylistMembership::All);
        assert_eq!(p.playlist_membership(0, &[0, 1]), PlaylistMembership::Some);
        assert_eq!(p.playlist_membership(0, &[1, 3]), PlaylistMembership::None);

        // Toggle partial adds missing tracks so all are present.
        p.toggle_tracks_in_playlist(0, &[0, 1]);
        assert_eq!(p.playlist_membership(0, &[0, 1]), PlaylistMembership::All);
        assert_eq!(p.library().unwrap().playlists[0].entries, vec![0, 2, 1]);

        // Toggle when all are present removes them.
        p.toggle_tracks_in_playlist(0, &[0, 1]);
        assert_eq!(p.playlist_membership(0, &[0, 1]), PlaylistMembership::None);
        assert_eq!(p.library().unwrap().playlists[0].entries, vec![2]);

        // Multi-row descending removal on selected playlist.
        p.add_tracks_to_playlist(0, &[0, 1, 3]); // [2, 0, 1, 3]
        p.selected = Some(0);
        p.sync_sidebar();
        p.remove_sidebar_rows(&[1, 3]);
        assert_eq!(p.sidebar(), &[2, 1]);

        // Deleting a playlist before the selected one preserves selection by path.
        p.selected = Some(1);
        p.sync_sidebar();
        let beta_path = p.library().unwrap().playlists[1].path.clone();
        assert!(p.delete_playlist(0));
        assert_eq!(p.selected(), Some(0));
        assert_eq!(p.library().unwrap().playlists[0].path, beta_path);

        // Deleting the selected playlist clears selection and removes its .m3u.
        assert!(p.delete_playlist(0));
        assert_eq!(p.selected(), None);
        assert!(p.library().unwrap().playlists.is_empty());
        assert!(!beta_path.exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn delete_database_files_removes_db_wal_and_shm() {
        let root = temp_music_dir();
        let db = root.join("library.db");
        let wal = root.join("library.db-wal");
        let shm = root.join("library.db-shm");
        std::fs::write(&db, b"db").unwrap();
        std::fs::write(&wal, b"wal").unwrap();
        std::fs::write(&shm, b"shm").unwrap();

        delete_database_files(&db).unwrap();
        assert!(!db.exists());
        assert!(!wal.exists());
        assert!(!shm.exists());

        // Succeeds when files are already absent.
        delete_database_files(&db).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn move_sidebar_rows_reorders_persists_m3u_and_updates_queue() {
        let root = temp_music_dir();
        let mut p = make_player(&root);
        p.add_tracks_to_playlist(0, &[0, 1, 2, 3]);
        p.select_playlist(Some(0));
        p.play_origin = p.sidebar.clone();
        assert_eq!(p.sidebar(), &[0, 1, 2, 3]);

        // Move single row downward (row 0 -> before 3 => [1, 2, 0, 3]).
        let moved = p.move_sidebar_rows(&[0], 3).unwrap();
        assert_eq!(moved, vec![2]);
        assert_eq!(p.sidebar(), &[1, 2, 0, 3]);
        assert_eq!(p.play_origin, vec![1, 2, 0, 3]);

        // No-op move returns None.
        assert_eq!(p.move_sidebar_rows(&[2], 2), None);
        assert_eq!(p.move_sidebar_rows(&[2], 3), None);

        // Move single row upward (row 3 -> before 0 => [3, 1, 2, 0]).
        let moved = p.move_sidebar_rows(&[3], 0).unwrap();
        assert_eq!(moved, vec![0]);
        assert_eq!(p.sidebar(), &[3, 1, 2, 0]);

        // Move multi-selection ([0, 2] -> before 4 => [1, 0, 3, 2]).
        let moved = p.move_sidebar_rows(&[0, 2], 4).unwrap();
        assert_eq!(moved, vec![2, 3]);
        assert_eq!(p.sidebar(), &[1, 0, 3, 2]);
        assert_eq!(p.play_origin, vec![1, 0, 3, 2]);

        // Verify .m3u order persisted on disk.
        let m3u_text = std::fs::read_to_string(&p.library().unwrap().playlists[0].path).unwrap();
        let lines = library::parse_m3u(&m3u_text);
        assert_eq!(lines, vec!["t1.mp3", "t0.mp3", "t3.mp3", "t2.mp3"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lru_map_evicts_least_recently_used() {
        let mut lru = LruMap::new(2);
        lru.insert("a", 1);
        lru.insert("b", 2);
        assert_eq!(lru.get(&"a"), Some(&1));
        lru.insert("c", 3);
        assert_eq!(lru.len(), 2);
        assert_eq!(lru.get(&"b"), None);
        assert_eq!(lru.get(&"a"), Some(&1));
        assert_eq!(lru.get(&"c"), Some(&3));
    }
}
