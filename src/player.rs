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

//! Playback and the music library. The egui shell calls these methods directly.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use crate::audio::Engine;
use crate::config::{self, Config};
use crate::library::{self, Library, Playlist, Track};
use crate::store::{
    self, LibraryPatch, PlaylistDraft, Store, SyncEvent, ThumbCommand, ThumbEvent, ThumbState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistMembership {
    None,
    Some,
    All,
}

pub struct Player {
    pub config: Config,
    engine: Engine,
    library: Option<Library>,
    store: Option<Store>,
    scan: Option<Receiver<SyncEvent>>,
    scan_progress: Option<(usize, usize)>,
    library_ready: bool,
    notify: Arc<dyn Fn() + Send + Sync>,
    thumb_cmd: Option<Sender<ThumbCommand>>,
    thumb_rx: Option<Receiver<ThumbEvent>>,
    thumbs: HashMap<String, Option<Vec<u8>>>,
    thumb_pending: HashSet<String>,
    frame_requests: Vec<PathBuf>,
    frame_request_set: HashSet<String>,
    last_prioritized: HashSet<String>,
    cover_generation: u64,
    invalidated_covers: Vec<String>,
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
        Self {
            config,
            engine,
            library: None,
            store: None,
            scan: None,
            scan_progress: None,
            library_ready: false,
            notify: Arc::new(|| {}),
            thumb_cmd: None,
            thumb_rx: None,
            thumbs: HashMap::new(),
            thumb_pending: HashSet::new(),
            frame_requests: Vec::new(),
            frame_request_set: HashSet::new(),
            last_prioritized: HashSet::new(),
            cover_generation: 0,
            invalidated_covers: Vec::new(),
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

    pub fn set_notify(&mut self, notify: Arc<dyn Fn() + Send + Sync>) {
        self.notify = notify;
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

    fn restart_thumb_worker(&mut self, dir: Option<PathBuf>) {
        self.thumbs.clear();
        self.thumb_pending.clear();
        self.frame_requests.clear();
        self.frame_request_set.clear();
        self.last_prioritized.clear();
        self.invalidated_covers.clear();
        self.cover_generation = self.cover_generation.wrapping_add(1);
        self.thumb_cmd = None;
        self.thumb_rx = None;
        if let Some(dir) = dir {
            let (cmd_tx, cmd_rx) = mpsc::channel();
            let (evt_tx, evt_rx) = mpsc::channel();
            store::spawn_thumb_worker(
                dir,
                config::database_path(),
                cmd_rx,
                evt_tx,
                Arc::clone(&self.notify),
            );
            self.thumb_cmd = Some(cmd_tx);
            self.thumb_rx = Some(evt_rx);
        }
    }

    pub fn start_diff(&mut self, dir: PathBuf) {
        if self.library.is_none() {
            self.library = Some(Library {
                root: dir.clone(),
                tracks: Vec::new(),
                playlists: Vec::new(),
            });
        }
        self.library_ready = false;
        self.scan_progress = None;
        self.restart_thumb_worker(Some(dir.clone()));
        let (tx, rx) = mpsc::channel();
        self.scan = Some(rx);
        let db = config::database_path();
        let notify = Arc::clone(&self.notify);
        std::thread::spawn(move || store::sync_directory(&dir, &db, tx, notify));
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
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
                        self.status = "Library sync stopped".into();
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
                        jpeg,
                    }) => {
                        self.thumbs.insert(path.clone(), jpeg);
                        self.thumb_pending.remove(&path);
                        self.last_prioritized.remove(&path);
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
        if self.thumbs.contains_key(&key) {
            return;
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
            .filter(|path| !self.thumbs.contains_key(path.to_string_lossy().as_ref()))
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

    pub(crate) fn thumbnail(&mut self, path: &Path) -> ThumbState {
        let key = path.to_string_lossy().into_owned();
        if let Some(cached) = self.thumbs.get(&key) {
            return match cached {
                Some(bytes) => ThumbState::Ready(bytes.clone()),
                None => ThumbState::Missing,
            };
        }
        if self.thumb_pending.contains(&key) {
            return ThumbState::Pending;
        }
        let state = self
            .store
            .as_ref()
            .and_then(|store| store.thumb(path).ok())
            .unwrap_or(ThumbState::Pending);
        match &state {
            ThumbState::Ready(bytes) => {
                self.thumbs.insert(key, Some(bytes.clone()));
            }
            ThumbState::Missing => {
                self.thumbs.insert(key, None);
            }
            ThumbState::Pending => {
                self.thumb_pending.insert(key);
            }
        }
        state
    }

    pub(crate) fn cover_generation(&self) -> u64 {
        self.cover_generation
    }

    pub(crate) fn take_invalidated_covers(&mut self) -> Vec<String> {
        std::mem::take(&mut self.invalidated_covers)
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
        if let Some(dir) = new_music {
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
            self.selected = None;
            self.sidebar.clear();
            self.play_origin.clear();
            self.playing_index = None;
            self.start_diff(dir);
        } else {
            self.engine.stop();
            self.playing = false;
            self.library = None;
            self.sidebar.clear();
            self.play_origin.clear();
            self.playing_index = None;
            self.selected = None;
            self.scan = None;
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

    pub(crate) fn delete_database(&mut self) {
        self.engine.stop();
        self.playing = false;
        self.heard = false;
        self.playing_index = None;
        self.play_origin.clear();
        self.sidebar.clear();
        self.selected = None;
        self.scan = None;
        self.scan_progress = None;
        self.restart_thumb_worker(None);
        self.store = None;
        self.library = None;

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
            self.status = "Choose a music folder first".into();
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
            self.status = "Nothing is playing".into();
            return;
        };
        let Some(index) = self.selected else {
            self.status = "Select a playlist first".into();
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
                self.thumbs.remove(&key);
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

    pub fn remember_window(&mut self, width: f32, height: f32) {
        if width >= 640.0 && height >= 480.0 {
            self.config.window_width = width;
            self.config.window_height = height;
        }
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
        self.sync_sidebar();
        self.status = if count == 0 {
            "No audio files in that folder".into()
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
            self.status = "Playback produced no audio".into();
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
                if self.status == "Playback produced no audio" {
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
}
