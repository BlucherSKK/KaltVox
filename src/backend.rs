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

//! Dedicated actor thread hosting `Player` (which owns a `!Send` audio sink)
//! and serializable DTOs pushed to the Tauri webview.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::audio;
use crate::config::Config;
use crate::library::{self, CoverEdit, TrackMetadata};
use crate::player::{self, CachedThumb, Player};

const POLL_INTERVAL: Duration = Duration::from_millis(50);
const PLAYBACK_EMIT_INTERVAL: Duration = Duration::from_millis(200);
const COVER_DEBOUNCE_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDto {
    pub name: String,
    pub props: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageOptionDto {
    pub code: String,
    pub native_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDto {
    pub music_dir: Option<String>,
    pub volume: f32,
    pub last_playlist: Option<String>,
    pub language: Option<String>,
    pub accent_color: Option<String>,
    pub resolved_language: String,
    pub translations: BTreeMap<String, String>,
    pub available_languages: Vec<LanguageOptionDto>,
    pub window_width: f32,
    pub window_height: f32,
    pub thumb_size: f32,
    pub thumb_blur: f32,
    pub discord_rpc: bool,
    pub discord_client_id: String,
    pub load_error: Option<String>,
    pub blocks: Vec<BlockDto>,
    pub donut_test_mode: String,
    pub testui: bool,
}

impl PartialEq for BlockDto {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.props == other.props
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDto {
    pub index: usize,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: f64,
    pub meta_line: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistDto {
    pub index: usize,
    pub name: String,
    pub entries: Vec<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub generation: u64,
    pub cover_generation: u64,
    pub has_music_dir: bool,
    pub tracks: Vec<TrackDto>,
    pub playlists: Vec<PlaylistDto>,
    pub sidebar: Vec<usize>,
    pub selected_playlist: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackDto {
    pub playing: bool,
    pub playing_index: Option<usize>,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f32,
    pub selected_playlist: Option<usize>,
    pub library_ready: bool,
    pub is_scanning: bool,
    pub scan_progress: Option<(usize, usize)>,
    pub notice: String,
    pub cover_generation: u64,
    pub library_generation: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDto {
    pub config: ConfigDto,
    pub library: LibraryDto,
    pub playback: PlaybackDto,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualizerDto {
    pub playing: bool,
    pub levels: Vec<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMetadataDto {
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

impl From<&TrackMetadata> for TrackMetadataDto {
    fn from(m: &TrackMetadata) -> Self {
        Self {
            title: m.title.clone(),
            artist: m.artist.clone(),
            album_artist: m.album_artist.clone(),
            album: m.album.clone(),
            year: m.year.clone(),
            track_number: m.track_number.clone(),
            track_total: m.track_total.clone(),
            disc_number: m.disc_number.clone(),
            disc_total: m.disc_total.clone(),
            genre: m.genre.clone(),
            comment: m.comment.clone(),
            composer: m.composer.clone(),
            original_artist: m.original_artist.clone(),
            copyright: m.copyright.clone(),
        }
    }
}

impl From<TrackMetadataDto> for TrackMetadata {
    fn from(m: TrackMetadataDto) -> Self {
        Self {
            title: m.title,
            artist: m.artist,
            album_artist: m.album_artist,
            album: m.album,
            year: m.year,
            track_number: m.track_number,
            track_total: m.track_total,
            disc_number: m.disc_number,
            disc_total: m.disc_total,
            genre: m.genre,
            comment: m.comment,
            composer: m.composer,
            original_artist: m.original_artist,
            copyright: m.copyright,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedMetadataDto {
    pub track_index: usize,
    pub path: String,
    pub file_name: String,
    pub meta: TrackMetadataDto,
    pub cover_data_url: Option<String>,
    pub format_label: String,
    pub duration_secs: f64,
    pub bitrate: Option<u32>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u8>,
    pub file_size: u64,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedCoverDto {
    pub token: u64,
    pub preview_data_url: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoversReadyPayload {
    pub cover_generation: u64,
    pub paths: Vec<String>,
}

pub enum CoverFetch {
    Ready(Arc<[u8]>),
    Missing,
    Pending,
}

pub fn donut_test_mode() -> &'static str {
    if cfg!(feature = "test_donat_scan") {
        "scan"
    } else if cfg!(feature = "test_donat_read_cache") {
        "cache"
    } else {
        ""
    }
}

pub fn config_to_dto(config: &Config) -> ConfigDto {
    let resolved_language = crate::i18n::resolve_lang(config.language.as_deref());
    let translations = crate::i18n::translations_map(resolved_language);
    let available_languages = crate::i18n::all_languages()
        .iter()
        .map(|p| LanguageOptionDto {
            code: p.code.to_string(),
            native_name: p.native_name.to_string(),
        })
        .collect();
    ConfigDto {
        music_dir: config.music_dir.as_ref().map(|p| p.display().to_string()),
        volume: config.volume,
        last_playlist: config.last_playlist.clone(),
        language: config.language.clone(),
        accent_color: config.accent_color.clone(),
        resolved_language: resolved_language.to_string(),
        translations,
        available_languages,
        window_width: config.window_width,
        window_height: config.window_height,
        thumb_size: config.thumb_size,
        thumb_blur: config.thumb_blur,
        discord_rpc: config.discord_rpc,
        discord_client_id: config.discord_client_id.clone(),
        load_error: config.load_error.clone(),
        blocks: config
            .blocks
            .iter()
            .map(|b| BlockDto {
                name: b.name.clone(),
                props: b.props.clone(),
            })
            .collect(),
        donut_test_mode: donut_test_mode().to_string(),
        testui: cfg!(feature = "testui"),
    }
}

fn library_to_dto(player: &Player) -> LibraryDto {
    let (has_music_dir, tracks, playlists) = match player.library() {
        Some(lib) => {
            let tracks = lib
                .tracks
                .iter()
                .enumerate()
                .map(|(index, t)| TrackDto {
                    index,
                    path: t.path.to_string_lossy().into_owned(),
                    title: t.display_title().to_string(),
                    artist: t.artist.clone(),
                    album: t.album.clone(),
                    duration_secs: t.duration.as_secs_f64(),
                    meta_line: player::meta_line(t),
                })
                .collect();
            let playlists = lib
                .playlists
                .iter()
                .enumerate()
                .map(|(index, p)| PlaylistDto {
                    index,
                    name: p.name.clone(),
                    entries: p.entries.clone(),
                })
                .collect();
            (true, tracks, playlists)
        }
        None => (false, Vec::new(), Vec::new()),
    };
    LibraryDto {
        generation: player.library_generation(),
        cover_generation: player.cover_generation(),
        has_music_dir,
        tracks,
        playlists,
        sidebar: player.sidebar().to_vec(),
        selected_playlist: player.selected(),
    }
}

fn playback_to_dto(player: &Player) -> PlaybackDto {
    let (position_secs, duration_secs) = player.timeline();
    PlaybackDto {
        playing: player.is_playing(),
        playing_index: player.playing_index(),
        position_secs,
        duration_secs,
        volume: player.config.volume,
        selected_playlist: player.selected(),
        library_ready: player.library_ready(),
        is_scanning: player.is_scanning(),
        scan_progress: player.scan_progress(),
        notice: player.notice(),
        cover_generation: player.cover_generation(),
        library_generation: player.library_generation(),
    }
}

fn library_fingerprint(player: &Player) -> (u64, u64, bool, Option<usize>, u64) {
    let mut hash: u64 = 14695981039346656037;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(1099511628211);
    };
    if let Some(lib) = player.library() {
        mix(&mut hash, lib.playlists.len() as u64);
        for p in &lib.playlists {
            for b in p.name.bytes() {
                mix(&mut hash, u64::from(b));
            }
            mix(&mut hash, 0xff);
            mix(&mut hash, p.entries.len() as u64);
            for &e in &p.entries {
                mix(&mut hash, e as u64);
            }
        }
    }
    (
        player.library_generation(),
        player.cover_generation(),
        player.library().is_some(),
        player.selected(),
        hash,
    )
}

pub fn encode_image_data_url(bytes: &[u8]) -> Option<String> {
    let mime = match bytes {
        [0xFF, 0xD8, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [b'G', b'I', b'F', 0x38, 0x37 | 0x39, b'a', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    };
    let (payload, content_type): (std::borrow::Cow<'_, [u8]>, &str) = if let Some(m) = mime {
        (std::borrow::Cow::Borrowed(bytes), m)
    } else {
        let decoded = image::load_from_memory(bytes).ok()?;
        let rgb = decoded.to_rgb8();
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        enc.encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
        (std::borrow::Cow::Owned(out), "image/jpeg")
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(payload.as_ref());
    Some(format!("data:{content_type};base64,{encoded}"))
}

enum ActorMsg {
    Wake,
    Bootstrap(Sender<BootstrapDto>),
    GetLibrary(Sender<LibraryDto>),
    GetConfig(Sender<ConfigDto>),
    GetTrackPath {
        index: usize,
        reply: Sender<Option<PathBuf>>,
    },
    GetCover {
        index: usize,
        reply: Sender<CoverFetch>,
    },
    TogglePlay,
    NextTrack,
    PrevTrack,
    SeekFrac(f32),
    PlayRow(usize),
    PlayLibraryTrack(usize),
    PlayIndices {
        indices: Vec<usize>,
        start: usize,
    },
    PlayPlaylist(usize),
    PreviewVolume(f32),
    CommitVolume,
    SelectPlaylist(Option<usize>),
    CreatePlaylist {
        name: String,
        reply: Sender<Result<(), String>>,
    },
    DeletePlaylist {
        index: usize,
        reply: Sender<bool>,
    },
    AddPlaying,
    ToggleTracksInPlaylist {
        playlist_index: usize,
        track_indices: Vec<usize>,
    },
    RemoveSidebarRows(Vec<usize>),
    MoveSidebarRows {
        rows: Vec<usize>,
        insert_before: usize,
        reply: Sender<Option<Vec<usize>>>,
    },
    PreviewThumbSettings {
        thumb_size: f32,
        thumb_blur: f32,
    },
    RevertThumbSettings {
        thumb_size: f32,
        thumb_blur: f32,
    },
    SaveSettings {
        music_dir: String,
        thumb_size: f32,
        thumb_blur: f32,
        language: Option<String>,
        accent_color: Option<String>,
        discord_rpc: bool,
        discord_client_id: String,
        reply: Sender<Result<ConfigDto, String>>,
    },
    DeleteDatabase,
    SaveTrackMetadata {
        track_index: usize,
        meta: TrackMetadata,
        cover: CoverEdit,
        reply: Sender<Result<(), String>>,
    },
    GetNeoWindowSize(Sender<Option<(f32, f32)>>),
    RememberWindow {
        neo: bool,
        width: f32,
        height: f32,
    },
    SaveSync {
        neo: bool,
        width: Option<f32>,
        height: Option<f32>,
        reply: Sender<()>,
    },
}

pub struct AppBackend {
    tx: Sender<ActorMsg>,
    viz: Arc<audio::Viz>,
    playing_flag: Arc<AtomicBool>,
    neo_style: AtomicBool,
    staged_covers: Mutex<HashMap<u64, Vec<u8>>>,
    next_cover_token: AtomicU64,
}

impl AppBackend {
    pub fn start(app: AppHandle, config: Config) -> Self {
        let (tx, rx) = mpsc::channel::<ActorMsg>();
        let viz = Arc::new(audio::Viz::new());
        let viz_worker = Arc::clone(&viz);
        let playing_flag = Arc::new(AtomicBool::new(false));
        let playing_flag_worker = Arc::clone(&playing_flag);
        let notify_tx = tx.clone();

        thread::Builder::new()
            .name("kaltvox-player".into())
            .spawn(move || {
                let mut player = Player::new_deferred(config, viz_worker);
                player.set_notify(Arc::new(move || {
                    let _ = notify_tx.send(ActorMsg::Wake);
                }));
                if donut_test_mode().is_empty() {
                    player.bootstrap_async();
                }

                let started_at = Instant::now();
                let mut bootstrapped_ui = false;
                let mut last_config = config_to_dto(&player.config);
                let mut last_lib_fp = library_fingerprint(&player);
                let mut last_playback = playback_to_dto(&player);
                let mut last_playback_emit = Instant::now();
                let mut pending_covers: HashSet<String> = HashSet::new();
                let mut covers_dirty_since: Option<Instant> = None;

                let mut config_dirty = false;
                let mut lib_dirty = false;
                let mut playback_force_emit = false;
                let mut discord = crate::discord::Watch::spawn();

                loop {
                    let wait = match rx.recv_timeout(POLL_INTERVAL) {
                        Ok(msg) => {
                            if matches!(msg, ActorMsg::Bootstrap(_)) {
                                bootstrapped_ui = true;
                            }
                            handle_msg(
                                msg,
                                &mut player,
                                &mut config_dirty,
                                &mut lib_dirty,
                                &mut playback_force_emit,
                                &mut pending_covers,
                                &mut covers_dirty_since,
                            );
                            true
                        }
                        Err(RecvTimeoutError::Timeout) => false,
                        Err(RecvTimeoutError::Disconnected) => break,
                    };
                    if wait {
                        while let Ok(msg) = rx.try_recv() {
                            if matches!(msg, ActorMsg::Bootstrap(_)) {
                                bootstrapped_ui = true;
                            }
                            handle_msg(
                                msg,
                                &mut player,
                                &mut config_dirty,
                                &mut lib_dirty,
                                &mut playback_force_emit,
                                &mut pending_covers,
                                &mut covers_dirty_since,
                            );
                        }
                    }

                    if bootstrapped_ui || started_at.elapsed() >= Duration::from_millis(80) {
                        player.ensure_engine();
                    }

                    let polled = player.poll();
                    let is_playing = player.is_playing();
                    playing_flag_worker.store(is_playing, Ordering::Relaxed);

                    let ready = player.take_ready_covers();
                    let invalidated = player.take_invalidated_covers();
                    if !ready.is_empty() || !invalidated.is_empty() {
                        for p in ready.into_iter().chain(invalidated.into_iter()) {
                            pending_covers.insert(p);
                        }
                        if covers_dirty_since.is_none() {
                            covers_dirty_since = Some(Instant::now());
                        }
                    }

                    if let Some(since) = covers_dirty_since {
                        if since.elapsed() >= COVER_DEBOUNCE_INTERVAL {
                            let paths: Vec<String> = pending_covers.drain().collect();
                            covers_dirty_since = None;
                            if !paths.is_empty() {
                                let _ = app.emit(
                                    "kaltvox-covers-ready",
                                    CoversReadyPayload {
                                        cover_generation: player.cover_generation(),
                                        paths,
                                    },
                                );
                            }
                        }
                    }

                    let cur_config = config_to_dto(&player.config);
                    if config_dirty || cur_config != last_config {
                        last_config = cur_config.clone();
                        config_dirty = false;
                        let _ = app.emit("kaltvox-config", cur_config);
                    }

                    let cur_lib_fp = library_fingerprint(&player);
                    if lib_dirty || polled && cur_lib_fp != last_lib_fp || cur_lib_fp != last_lib_fp
                    {
                        last_lib_fp = cur_lib_fp;
                        lib_dirty = false;
                        let dto = library_to_dto(&player);
                        let _ = app.emit("kaltvox-library", dto);
                    }

                    let cur_playback = playback_to_dto(&player);
                    let playback_changed_non_pos = cur_playback.playing != last_playback.playing
                        || cur_playback.playing_index != last_playback.playing_index
                        || cur_playback.selected_playlist != last_playback.selected_playlist
                        || cur_playback.library_ready != last_playback.library_ready
                        || cur_playback.is_scanning != last_playback.is_scanning
                        || cur_playback.scan_progress != last_playback.scan_progress
                        || cur_playback.notice != last_playback.notice
                        || cur_playback.cover_generation != last_playback.cover_generation
                        || cur_playback.library_generation != last_playback.library_generation
                        || (cur_playback.volume - last_playback.volume).abs() > 0.0005
                        || (cur_playback.duration_secs - last_playback.duration_secs).abs() > 0.05;
                    let position_tick = is_playing
                        && last_playback_emit.elapsed() >= PLAYBACK_EMIT_INTERVAL
                        && (cur_playback.position_secs - last_playback.position_secs).abs() > 0.01;
                    let stopped_pos_changed = !is_playing
                        && (cur_playback.position_secs - last_playback.position_secs).abs() > 0.05;

                    if playback_force_emit
                        || playback_changed_non_pos
                        || position_tick
                        || stopped_pos_changed
                    {
                        last_playback = cur_playback.clone();
                        last_playback_emit = Instant::now();
                        playback_force_emit = false;
                        let _ = app.emit("kaltvox-playback", cur_playback);
                    }

                    discord.sync(player.discord_view());
                }
            })
            .expect("failed to spawn kaltvox-player actor thread");

        Self {
            tx,
            viz,
            playing_flag,
            neo_style: AtomicBool::new(false),
            staged_covers: Mutex::new(HashMap::new()),
            next_cover_token: AtomicU64::new(1),
        }
    }

    fn request<T>(&self, make: impl FnOnce(Sender<T>) -> ActorMsg) -> Result<T, String> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.tx.send(make(reply_tx)).map_err(|_| "Player thread stopped".to_string())?;
        reply_rx.recv().map_err(|_| "Player thread dropped reply".to_string())
    }

    pub fn bootstrap(&self) -> Result<BootstrapDto, String> {
        self.request(ActorMsg::Bootstrap)
    }

    pub fn get_library(&self) -> Result<LibraryDto, String> {
        self.request(ActorMsg::GetLibrary)
    }

    pub fn get_config(&self) -> Result<ConfigDto, String> {
        self.request(ActorMsg::GetConfig)
    }

    pub fn visualizer_levels(&self) -> VisualizerDto {
        let playing = self.playing_flag.load(Ordering::Relaxed);
        let levels = if playing {
            self.viz.levels().to_vec()
        } else {
            vec![0.0; audio::BANDS]
        };
        VisualizerDto {
            playing,
            levels,
        }
    }

    pub fn cover_by_track_index(&self, index: usize) -> CoverFetch {
        self.request(|reply| ActorMsg::GetCover {
            index,
            reply,
        })
        .unwrap_or(CoverFetch::Missing)
    }

    pub fn toggle_play(&self) {
        let _ = self.tx.send(ActorMsg::TogglePlay);
    }

    pub fn next_track(&self) {
        let _ = self.tx.send(ActorMsg::NextTrack);
    }

    pub fn prev_track(&self) {
        let _ = self.tx.send(ActorMsg::PrevTrack);
    }

    pub fn seek_frac(&self, frac: f32) {
        let _ = self.tx.send(ActorMsg::SeekFrac(frac));
    }

    pub fn play_row(&self, row: usize) {
        let _ = self.tx.send(ActorMsg::PlayRow(row));
    }

    pub fn play_library_track(&self, index: usize) {
        let _ = self.tx.send(ActorMsg::PlayLibraryTrack(index));
    }

    pub fn play_indices(&self, indices: Vec<usize>, start: usize) {
        let _ = self.tx.send(ActorMsg::PlayIndices {
            indices,
            start,
        });
    }

    pub fn play_playlist(&self, index: usize) {
        let _ = self.tx.send(ActorMsg::PlayPlaylist(index));
    }

    pub fn preview_volume(&self, volume: f32) {
        let _ = self.tx.send(ActorMsg::PreviewVolume(volume));
    }

    pub fn commit_volume(&self) {
        let _ = self.tx.send(ActorMsg::CommitVolume);
    }

    pub fn select_playlist(&self, index: Option<usize>) {
        let _ = self.tx.send(ActorMsg::SelectPlaylist(index));
    }

    pub fn create_playlist(&self, name: String) -> Result<(), String> {
        self.request(|reply| ActorMsg::CreatePlaylist {
            name,
            reply,
        })?
    }

    pub fn delete_playlist(&self, index: usize) -> Result<bool, String> {
        self.request(|reply| ActorMsg::DeletePlaylist {
            index,
            reply,
        })
    }

    pub fn add_playing(&self) {
        let _ = self.tx.send(ActorMsg::AddPlaying);
    }

    pub fn toggle_tracks_in_playlist(&self, playlist_index: usize, track_indices: Vec<usize>) {
        let _ = self.tx.send(ActorMsg::ToggleTracksInPlaylist {
            playlist_index,
            track_indices,
        });
    }

    pub fn remove_sidebar_rows(&self, rows: Vec<usize>) {
        let _ = self.tx.send(ActorMsg::RemoveSidebarRows(rows));
    }

    pub fn move_sidebar_rows(
        &self,
        rows: Vec<usize>,
        insert_before: usize,
    ) -> Result<Option<Vec<usize>>, String> {
        self.request(|reply| ActorMsg::MoveSidebarRows {
            rows,
            insert_before,
            reply,
        })
    }

    pub fn preview_thumb_settings(&self, thumb_size: f32, thumb_blur: f32) {
        let _ = self.tx.send(ActorMsg::PreviewThumbSettings {
            thumb_size,
            thumb_blur,
        });
    }

    pub fn revert_thumb_settings(&self, thumb_size: f32, thumb_blur: f32) {
        let _ = self.tx.send(ActorMsg::RevertThumbSettings {
            thumb_size,
            thumb_blur,
        });
    }

    pub fn set_neo_style(&self, neo: bool) {
        self.neo_style.store(neo, Ordering::Relaxed);
    }

    pub fn is_neo_style(&self) -> bool {
        self.neo_style.load(Ordering::Relaxed)
    }

    pub fn saved_neo_window_size(&self) -> Result<Option<(f32, f32)>, String> {
        self.request(ActorMsg::GetNeoWindowSize)
    }

    pub fn save_settings(
        &self,
        music_dir: String,
        thumb_size: f32,
        thumb_blur: f32,
        language: Option<String>,
        accent_color: Option<String>,
        discord_rpc: bool,
        discord_client_id: String,
    ) -> Result<ConfigDto, String> {
        self.request(|reply| ActorMsg::SaveSettings {
            music_dir,
            thumb_size,
            thumb_blur,
            language,
            accent_color,
            discord_rpc,
            discord_client_id,
            reply,
        })?
    }

    pub fn delete_database(&self) {
        let _ = self.tx.send(ActorMsg::DeleteDatabase);
    }

    pub fn read_track_metadata(&self, track_index: usize) -> Result<LoadedMetadataDto, String> {
        let path = self
            .request(|reply| ActorMsg::GetTrackPath {
                index: track_index,
                reply,
            })?
            .ok_or_else(|| {
                crate::i18n::tr(crate::i18n::active_lang(), "err_track_not_found").to_string()
            })?;
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("—").to_string();
        match library::read_track_metadata(&path) {
            Ok(loaded) => {
                let cover_data_url =
                    loaded.embedded_cover.as_deref().and_then(encode_image_data_url);
                Ok(LoadedMetadataDto {
                    track_index,
                    path: path.display().to_string(),
                    file_name,
                    meta: TrackMetadataDto::from(&loaded.meta),
                    cover_data_url,
                    format_label: loaded.format_label,
                    duration_secs: loaded.duration.as_secs_f64(),
                    bitrate: loaded.bitrate,
                    sample_rate: loaded.sample_rate,
                    channels: loaded.channels,
                    file_size: loaded.file_size,
                    error: None,
                })
            }
            Err(err) => Ok(LoadedMetadataDto {
                track_index,
                path: path.display().to_string(),
                file_name,
                meta: TrackMetadataDto::default(),
                cover_data_url: None,
                format_label: "—".to_string(),
                duration_secs: 0.0,
                bitrate: None,
                sample_rate: None,
                channels: None,
                file_size: 0,
                error: Some(err),
            }),
        }
    }

    pub fn stage_cover_bytes(&self, bytes: Vec<u8>) -> u64 {
        let token = self.next_cover_token.fetch_add(1, Ordering::Relaxed);
        let mut guard = self.staged_covers.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(token, bytes);
        token
    }

    pub fn discard_staged_cover(&self, token: u64) {
        let mut guard = self.staged_covers.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&token);
    }

    fn take_staged_cover(&self, token: u64) -> Option<Vec<u8>> {
        let mut guard = self.staged_covers.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&token)
    }

    pub fn save_track_metadata(
        &self,
        track_index: usize,
        meta: TrackMetadataDto,
        cover_mode: &str,
        cover_token: Option<u64>,
    ) -> Result<(), String> {
        let cover = match cover_mode {
            "remove" => CoverEdit::Remove,
            "replace" => {
                let token = cover_token.ok_or_else(|| {
                    crate::i18n::tr(crate::i18n::active_lang(), "err_no_cover_selected").to_string()
                })?;
                let bytes = self.take_staged_cover(token).ok_or_else(|| {
                    crate::i18n::tr(crate::i18n::active_lang(), "err_cover_expired").to_string()
                })?;
                CoverEdit::Replace(bytes)
            }
            _ => CoverEdit::Keep,
        };
        let res = self.request(|reply| ActorMsg::SaveTrackMetadata {
            track_index,
            meta: meta.into(),
            cover,
            reply,
        })?;
        res
    }

    pub fn remember_window(&self, width: f32, height: f32) {
        let neo = self.is_neo_style();
        let _ = self.tx.send(ActorMsg::RememberWindow {
            neo,
            width,
            height,
        });
    }

    pub fn save_sync(&self, width: Option<f32>, height: Option<f32>) {
        let neo = self.is_neo_style();
        let _ = self.request(|reply| ActorMsg::SaveSync {
            neo,
            width,
            height,
            reply,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_msg(
    msg: ActorMsg,
    player: &mut Player,
    config_dirty: &mut bool,
    lib_dirty: &mut bool,
    playback_force_emit: &mut bool,
    pending_covers: &mut HashSet<String>,
    covers_dirty_since: &mut Option<Instant>,
) {
    match msg {
        ActorMsg::Wake => {}
        ActorMsg::Bootstrap(reply) => {
            let _ = reply.send(BootstrapDto {
                config: config_to_dto(&player.config),
                library: library_to_dto(player),
                playback: playback_to_dto(player),
            });
        }
        ActorMsg::GetLibrary(reply) => {
            let _ = reply.send(library_to_dto(player));
        }
        ActorMsg::GetConfig(reply) => {
            let _ = reply.send(config_to_dto(&player.config));
        }
        ActorMsg::GetTrackPath {
            index,
            reply,
        } => {
            let path =
                player.library().and_then(|lib| lib.tracks.get(index)).map(|t| t.path.clone());
            let _ = reply.send(path);
        }
        ActorMsg::GetCover {
            index,
            reply,
        } => {
            let fetched = match player.cover_for_track_index(index) {
                Some((_, CachedThumb::Ready(_, bytes))) => CoverFetch::Ready(bytes),
                Some((_, CachedThumb::Missing)) | None => CoverFetch::Missing,
                Some((_, CachedThumb::Pending)) => CoverFetch::Pending,
            };
            let _ = reply.send(fetched);
        }
        ActorMsg::TogglePlay => {
            player.toggle_play();
            *playback_force_emit = true;
        }
        ActorMsg::NextTrack => {
            player.next_track();
            *playback_force_emit = true;
        }
        ActorMsg::PrevTrack => {
            player.prev_track();
            *playback_force_emit = true;
        }
        ActorMsg::SeekFrac(frac) => {
            player.seek_frac(frac);
            *playback_force_emit = true;
        }
        ActorMsg::PlayRow(row) => {
            player.play_row(row);
            *playback_force_emit = true;
        }
        ActorMsg::PlayLibraryTrack(index) => {
            player.play_library_track(index);
            *playback_force_emit = true;
        }
        ActorMsg::PlayIndices {
            indices,
            start,
        } => {
            player.play_indices(&indices, start);
            *playback_force_emit = true;
        }
        ActorMsg::PlayPlaylist(index) => {
            player.play_playlist(index);
            *lib_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::PreviewVolume(volume) => {
            player.preview_volume(volume);
            *playback_force_emit = true;
        }
        ActorMsg::CommitVolume => {
            player.commit_volume();
            *config_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::SelectPlaylist(index) => {
            player.select_playlist(index);
            *lib_dirty = true;
            *config_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::CreatePlaylist {
            name,
            reply,
        } => {
            player.create_playlist(&name);
            *lib_dirty = true;
            *playback_force_emit = true;
            let res = if player.status.is_empty() {
                Ok(())
            } else {
                Err(player.status.clone())
            };
            let _ = reply.send(res);
        }
        ActorMsg::DeletePlaylist {
            index,
            reply,
        } => {
            let ok = player.delete_playlist(index);
            *lib_dirty = true;
            *config_dirty = true;
            *playback_force_emit = true;
            let _ = reply.send(ok);
        }
        ActorMsg::AddPlaying => {
            player.add_playing();
            *lib_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::ToggleTracksInPlaylist {
            playlist_index,
            track_indices,
        } => {
            player.toggle_tracks_in_playlist(playlist_index, &track_indices);
            *lib_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::RemoveSidebarRows(rows) => {
            player.remove_sidebar_rows(&rows);
            *lib_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::MoveSidebarRows {
            rows,
            insert_before,
            reply,
        } => {
            let moved = player.move_sidebar_rows(&rows, insert_before);
            if moved.is_some() {
                *lib_dirty = true;
            }
            *playback_force_emit = true;
            let _ = reply.send(moved);
        }
        ActorMsg::PreviewThumbSettings {
            thumb_size,
            thumb_blur,
        } => {
            player.set_thumb_size(thumb_size);
            player.set_thumb_blur(thumb_blur);
            *config_dirty = true;
        }
        ActorMsg::RevertThumbSettings {
            thumb_size,
            thumb_blur,
        } => {
            player.set_thumb_size(thumb_size);
            player.set_thumb_blur(thumb_blur);
            *config_dirty = true;
        }
        ActorMsg::SaveSettings {
            music_dir,
            thumb_size,
            thumb_blur,
            language,
            accent_color,
            discord_rpc,
            discord_client_id,
            reply,
        } => {
            player.set_thumb_size(thumb_size.round());
            player.set_thumb_blur((thumb_blur * 10.0).round() / 10.0);
            player.set_music_dir(&music_dir);
            player.set_language(language);
            player.set_accent_color(accent_color);
            player.set_discord_rpc(discord_rpc, &discord_client_id);
            player.commit_settings();
            *config_dirty = true;
            *lib_dirty = true;
            *playback_force_emit = true;
            let _ = reply.send(Ok(config_to_dto(&player.config)));
        }
        ActorMsg::DeleteDatabase => {
            player.delete_database();
            *lib_dirty = true;
            *playback_force_emit = true;
        }
        ActorMsg::SaveTrackMetadata {
            track_index,
            meta,
            cover,
            reply,
        } => {
            let res = player.save_track_metadata(track_index, &meta, &cover);
            if res.is_ok() {
                *lib_dirty = true;
                for p in player.take_invalidated_covers() {
                    pending_covers.insert(p);
                }
                if !pending_covers.is_empty() && covers_dirty_since.is_none() {
                    *covers_dirty_since = Some(Instant::now() - COVER_DEBOUNCE_INTERVAL);
                }
            }
            *playback_force_emit = true;
            let _ = reply.send(res);
        }
        ActorMsg::GetNeoWindowSize(reply) => {
            let size = match (player.config.neo_window_width, player.config.neo_window_height) {
                (Some(w), Some(h)) => Some((w, h)),
                _ => None,
            };
            let _ = reply.send(size);
        }
        ActorMsg::RememberWindow {
            neo,
            width,
            height,
        } => {
            player.remember_window_for_style(neo, width, height);
        }
        ActorMsg::SaveSync {
            neo,
            width,
            height,
            reply,
        } => {
            player.save_window_and_config_for_style(neo, width, height);
            let _ = reply.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_metadata_dto_roundtrip() {
        let dto = TrackMetadataDto {
            title: "Title".into(),
            artist: "Artist".into(),
            album_artist: "Album Artist".into(),
            album: "Album".into(),
            year: "2026".into(),
            track_number: "2".into(),
            track_total: "10".into(),
            disc_number: "1".into(),
            disc_total: "2".into(),
            genre: "NDH".into(),
            comment: "Note".into(),
            composer: "Composer".into(),
            original_artist: "Original".into(),
            copyright: "2026 Label".into(),
        };
        let native: TrackMetadata = dto.clone().into();
        let back = TrackMetadataDto::from(&native);
        assert_eq!(back.title, dto.title);
        assert_eq!(back.artist, dto.artist);
        assert_eq!(back.album_artist, dto.album_artist);
        assert_eq!(back.album, dto.album);
        assert_eq!(back.year, dto.year);
        assert_eq!(back.track_number, dto.track_number);
        assert_eq!(back.track_total, dto.track_total);
        assert_eq!(back.disc_number, dto.disc_number);
        assert_eq!(back.disc_total, dto.disc_total);
        assert_eq!(back.genre, dto.genre);
        assert_eq!(back.comment, dto.comment);
        assert_eq!(back.composer, dto.composer);
        assert_eq!(back.original_artist, dto.original_artist);
        assert_eq!(back.copyright, dto.copyright);
    }

    #[test]
    fn encode_image_data_url_detects_magic_headers_and_rejects_garbage() {
        let png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00];
        let jpeg = [0xFFu8, 0xD8, 0xFF, 0xE0, 0x00];
        let webp = [b'R', b'I', b'F', b'F', 0x10, 0x00, 0x00, 0x00, b'W', b'E', b'B', b'P'];

        assert!(encode_image_data_url(&png).unwrap().starts_with("data:image/png;base64,"));
        assert!(encode_image_data_url(&jpeg).unwrap().starts_with("data:image/jpeg;base64,"));
        assert!(encode_image_data_url(&webp).unwrap().starts_with("data:image/webp;base64,"));
        assert!(encode_image_data_url(b"not-an-image").is_none());
    }
}
