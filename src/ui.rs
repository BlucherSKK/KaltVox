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

//! Factorio-style panels. Each panel is a fixed block; the XML file places and paints it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, CursorIcon, FontId, Rect, Sense, Stroke, Vec2};

use crate::audio::{self, BANDS};
use crate::config::{self, Block, Config};
use crate::library::Library;
use crate::player::{self, CachedThumb, LruMap, Player, PlaylistMembership};
use crate::store::CoverHash;

const FULL_TEX_CACHE_CAP: usize = 16;
const ROW_TEX_CACHE_CAP: usize = 512;
const ROW_PREFETCH_QUEUE_CAP: usize = 192;
const ROW_DECODE_APPLY_CAP: usize = 64;
const ROW_DECODE_RECV_CAP: usize = 256;

const SCROLL_SENSITIVITY: f32 = 2.0;
const SCROLL_INERTIA_DECAY: f32 = 0.22;
const SCROLL_STOP_DISTANCE: f32 = 0.75;
const SCROLL_MAX_VEL: f32 = 16_000.0;

struct ParsedBlock {
    name: String,
    block: Block,
    z_index: i32,
    opacity: f32,
    bg: Color32,
    text: Color32,
    border_px: f32,
    border_color: Color32,
    accent: Color32,
    font_size: f32,
    title: String,
    title_upper: String,
    header_h: f32,
    header_bg: Color32,
    header_fg: Color32,
}

impl ParsedBlock {
    fn from_config(config: &Config, name: &str, window_accent: Color32) -> Option<Self> {
        let block = config.block(name)?;
        let opacity = config::number(block, "opacity", 1.0).clamp(0.0, 1.0);
        let bg = paint_color(block, "background").unwrap_or(rgb(0x3c, 0x34, 0x2c));
        let text = paint_color(block, "color").unwrap_or(TEXT_PRIMARY);
        let border_px = config::number(block, "border", 0.0).max(0.0);
        let border_color = paint_color(block, "borderColor").unwrap_or(BORDER);
        let accent = window_accent;
        let font_size = config::number(block, "fontSize", 14.0).clamp(10.0, 32.0);
        let title = config::text(block, "title").to_string();
        let title_upper = title.to_uppercase();
        let header_h = if name == "titleBar" || name == "tracksDok" || title.is_empty() {
            0.0
        } else {
            config::number(block, "headerHeight", 24.0).clamp(16.0, 48.0)
        };
        let header_bg = paint_color(block, "headerBackground").unwrap_or(lighten(bg, 18));
        let header_fg = paint_color(block, "headerColor").unwrap_or(AMBER);
        Some(Self {
            name: name.to_string(),
            block: block.clone(),
            z_index: config::z_index(block),
            opacity,
            bg,
            text,
            border_px,
            border_color,
            accent,
            font_size,
            title,
            title_upper,
            header_h,
            header_bg,
            header_fg,
        })
    }
}

struct LayoutCache {
    window_bg: Color32,
    tracks_panel_bg: Color32,
    tracks_panel_edge: Color32,
    tracks_block: Option<Block>,
    blocks: Vec<ParsedBlock>,
    settings_block: Option<ParsedBlock>,
}

impl LayoutCache {
    fn from_config(config: &Config) -> Self {
        let window_block = config.block("window");
        let window_bg = window_block
            .and_then(|b| paint_color(b, "background"))
            .unwrap_or(rgb(0x1e, 0x1a, 0x16));
        let window_accent = window_block.and_then(|b| paint_color(b, "accent")).unwrap_or(ACCENT);
        let tracks_raw = config.block("tracksDok");
        let tracks_panel_bg =
            tracks_raw.and_then(|b| paint_color(b, "background")).unwrap_or(rgb(0x3c, 0x34, 0x2c));
        let tracks_panel_edge =
            tracks_raw.and_then(|b| paint_color(b, "borderColor")).unwrap_or(BORDER);
        let mut blocks = Vec::new();
        for name in [
            "titleBar",
            "playlistDok",
            "trackTabs",
            "tracksDok",
            "nowPlaying",
            "visualizer",
            "transport",
        ] {
            if let Some(raw) = config.block(name) {
                if config::visible(raw) {
                    if let Some(parsed) = ParsedBlock::from_config(config, name, window_accent) {
                        blocks.push(parsed);
                    }
                }
            }
        }
        blocks.sort_by_key(|b| b.z_index);
        let settings_block = ParsedBlock::from_config(config, "settings", window_accent);
        Self {
            window_bg,
            tracks_panel_bg,
            tracks_panel_edge,
            tracks_block: tracks_raw.cloned(),
            blocks,
            settings_block,
        }
    }
}

struct RowDecodeJob {
    hash: CoverHash,
    gen: u64,
    target_px: u32,
    sigma_px: f32,
    bytes: Arc<[u8]>,
}

struct RowDecodeDone {
    hash: CoverHash,
    gen: u64,
    image: Option<egui::ColorImage>,
}

struct RowDecodeQueue {
    visible: VecDeque<RowDecodeJob>,
    prefetch: VecDeque<RowDecodeJob>,
    closed: bool,
}

struct RowCoverWorker {
    queue: Arc<(Mutex<RowDecodeQueue>, Condvar)>,
    rx: Receiver<RowDecodeDone>,
    gen: Arc<AtomicU64>,
}

impl RowCoverWorker {
    fn spawn(ctx: egui::Context) -> Self {
        let queue = Arc::new((
            Mutex::new(RowDecodeQueue {
                visible: VecDeque::new(),
                prefetch: VecDeque::new(),
                closed: false,
            }),
            Condvar::new(),
        ));
        let (done_tx, done_rx) = mpsc::channel::<RowDecodeDone>();
        let gen = Arc::new(AtomicU64::new(0));
        let worker_count =
            std::thread::available_parallelism().map(|n| n.get().clamp(2, 4)).unwrap_or(2);
        for _ in 0..worker_count {
            let queue = Arc::clone(&queue);
            let done_tx = done_tx.clone();
            let gen_worker = Arc::clone(&gen);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let (lock, cvar) = &*queue;
                        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
                        while q.visible.is_empty() && q.prefetch.is_empty() && !q.closed {
                            q = cvar.wait(q).unwrap_or_else(|e| e.into_inner());
                        }
                        if let Some(job) = q.visible.pop_front().or_else(|| q.prefetch.pop_front())
                        {
                            job
                        } else {
                            break;
                        }
                    };
                    if job.gen != gen_worker.load(Ordering::Relaxed) {
                        continue;
                    }
                    let image = image::load_from_memory(&job.bytes).ok().map(|img| {
                        let rgba = resample_and_blur_cover(&img, job.target_px, job.sigma_px);
                        let size = [rgba.width() as usize, rgba.height() as usize];
                        egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())
                    });
                    if done_tx
                        .send(RowDecodeDone {
                            hash: job.hash,
                            gen: job.gen,
                            image,
                        })
                        .is_err()
                    {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self {
            queue,
            rx: done_rx,
            gen,
        }
    }

    fn enqueue(&self, job: RowDecodeJob, visible: bool) -> bool {
        let (lock, cvar) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        if q.closed {
            return false;
        }
        if visible {
            q.visible.push_front(job);
            cvar.notify_one();
            true
        } else if q.prefetch.len() >= ROW_PREFETCH_QUEUE_CAP {
            false
        } else {
            q.prefetch.push_back(job);
            cvar.notify_one();
            true
        }
    }

    fn promote(&self, hash: CoverHash) {
        let (lock, cvar) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = q.prefetch.iter().position(|job| job.hash == hash) {
            if let Some(job) = q.prefetch.remove(pos) {
                q.visible.push_front(job);
                cvar.notify_one();
            }
        } else if let Some(pos) = q.visible.iter().position(|job| job.hash == hash) {
            if pos > 0 {
                if let Some(job) = q.visible.remove(pos) {
                    q.visible.push_front(job);
                }
            }
        }
    }

    fn current_gen(&self) -> u64 {
        self.gen.load(Ordering::Relaxed)
    }

    fn bump_gen(&self) -> u64 {
        let next = self.gen.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        let (lock, _) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        q.visible.clear();
        q.prefetch.clear();
        next
    }
}

impl Drop for RowCoverWorker {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.queue;
        let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
        q.closed = true;
        q.visible.clear();
        q.prefetch.clear();
        cvar.notify_all();
    }
}

const DARK_BG: Color32 = Color32::from_rgb(0x2a, 0x24, 0x1e);
const PANEL_BG: Color32 = Color32::from_rgb(0x3c, 0x34, 0x2c);
const HEADER_BG: Color32 = Color32::from_rgb(0x4a, 0x3f, 0x33);
const BORDER: Color32 = Color32::from_rgb(0x12, 0x0e, 0x0b);
const SLOT_BG: Color32 = Color32::from_rgb(0x16, 0x12, 0x0e);
const ROW_ACTIVE: Color32 = Color32::from_rgb(0x5c, 0x43, 0x24);
const ROW_SELECTED: Color32 = Color32::from_rgb(0x4c, 0x41, 0x34);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf3, 0xe6, 0xd0);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0xc4, 0xb4, 0x9a);
const TEXT_MUTED: Color32 = Color32::from_rgb(0xa8, 0x98, 0x80);
const AMBER: Color32 = Color32::from_rgb(0xff, 0xb1, 0x43);
const ACCENT: Color32 = Color32::from_rgb(0xff, 0x9f, 0x1c);
const SCROLL_THUMB: Color32 = Color32::from_rgb(0x6e, 0x62, 0x54);
const SCROLL_THUMB_HOVER: Color32 = Color32::from_rgb(0x85, 0x77, 0x66);
const DARK_INK: Color32 = Color32::from_rgb(0x1c, 0x12, 0x08);
const BUTTON_FACE: Color32 = Color32::from_rgb(0x4a, 0x40, 0x36);
const BUTTON_HOVER: Color32 = Color32::from_rgb(0x5c, 0x51, 0x44);
const DANGER_BG: Color32 = Color32::from_rgb(0xa8, 0x32, 0x26);
const DANGER_HOVER: Color32 = Color32::from_rgb(0xc9, 0x3e, 0x30);

#[derive(Clone, Copy, PartialEq, Eq)]
enum CenterTab {
    Library,
    Playlists,
    Signal,
    Chosen,
}

#[derive(Clone)]
enum ContextMenuKind {
    LibraryTracks {
        tracks: Vec<usize>,
        play_start: usize,
        title: String,
        header: Option<String>,
        single_library_track: bool,
    },
    PlaylistTracks {
        rows: Vec<usize>,
        clicked_row: usize,
    },
    PlaylistItem {
        playlist_index: usize,
        playlist_name: String,
    },
}

struct OpenContextMenu {
    pos: egui::Pos2,
    kind: ContextMenuKind,
    opened_frame: u64,
    playlist_submenu_open: bool,
}

struct PlaylistDrag {
    playlist_index: usize,
    rows: Vec<usize>,
    label: String,
}

struct MetadataEditorState {
    track_index: usize,
    path: std::path::PathBuf,
    meta: crate::library::TrackMetadata,
    cover_edit: crate::library::CoverEdit,
    cover_preview: Option<egui::TextureHandle>,
    format_label: String,
    duration: Duration,
    bitrate: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u8>,
    file_size: u64,
    error: Option<String>,
}

enum ModalDialog {
    PickPlaylist {
        tracks: Vec<usize>,
        title: String,
    },
    ConfirmDeletePlaylist {
        playlist_index: usize,
        playlist_name: String,
    },
    EditMetadata(Box<MetadataEditorState>),
}

const ROW_H: f32 = 28.0;

#[derive(Clone)]
struct SettingsSnapshot {
    music_dir: Option<std::path::PathBuf>,
    thumb_size: f32,
    thumb_blur: f32,
}

const fn donut_test_mode() -> bool {
    cfg!(feature = "test_donat_scan") || cfg!(feature = "test_donat_read_cache")
}

pub struct KaltVoxApp {
    player: Player,
    settings_open: bool,
    settings_snapshot: Option<SettingsSnapshot>,
    playlist_name: String,
    music_draft: String,
    thumb_size_draft: String,
    thumb_blur_draft: String,
    cover_for: Option<String>,
    cover: Option<egui::TextureHandle>,
    cover_hashes: HashMap<String, Option<CoverHash>>,
    full_textures: LruMap<CoverHash, egui::TextureHandle>,
    row_textures: LruMap<CoverHash, egui::TextureHandle>,
    row_decode_inflight: HashSet<CoverHash>,
    row_decode_failed: HashSet<CoverHash>,
    row_decode_worker: RowCoverWorker,
    row_tex_key: (u32, u32),
    cover_generation: u64,
    theme_applied: bool,
    layout_cache: LayoutCache,
    cached_groups: Vec<ArtistGroup>,
    cached_groups_gen: u64,
    close_saved: bool,
    center: CenterTab,
    followed_playlist: bool,
    open_artists: HashSet<String>,
    open_albums: HashSet<String>,
    folds_ready: bool,
    viz_levels: [f32; BANDS],
    viz_last_frame: Option<Instant>,
    lib_selected: HashSet<usize>,
    lib_anchor: Option<usize>,
    chosen_selected: HashSet<usize>,
    chosen_anchor: Option<usize>,
    chosen_playlist_id: Option<usize>,
    context_menu: Option<OpenContextMenu>,
    modal: Option<ModalDialog>,
    playlist_drag: Option<PlaylistDrag>,
    _tray: Option<crate::tray::TrayHandle>,
    tray_rx: std::sync::mpsc::Receiver<crate::tray::TrayCommand>,
}

impl KaltVoxApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        let settings_open = config.block("settings").map(config::visible).unwrap_or(false);
        let music_draft =
            config.music_dir.as_ref().map(|path| path.display().to_string()).unwrap_or_default();
        let thumb_size_draft = format!("{}", config.thumb_size.round() as i32);
        let thumb_blur_draft = format_blur(config.thumb_blur);
        let settings_snapshot = settings_open.then(|| SettingsSnapshot {
            music_dir: config.music_dir.clone(),
            thumb_size: config.thumb_size,
            thumb_blur: config.thumb_blur,
        });
        let layout_cache = LayoutCache::from_config(&config);
        let mut player = Player::new(config);
        let ctx = cc.egui_ctx.clone();
        player.set_notify(std::sync::Arc::new(move || ctx.request_repaint()));
        if !donut_test_mode() {
            player.bootstrap();
        }
        let row_decode_worker = RowCoverWorker::spawn(cc.egui_ctx.clone());
        let (tray, tray_rx) = crate::tray::spawn(cc.egui_ctx.clone());
        let cover_generation = player.cover_generation();
        Self {
            player,
            settings_open,
            settings_snapshot,
            playlist_name: String::new(),
            music_draft,
            thumb_size_draft,
            thumb_blur_draft,
            cover_for: None,
            cover: None,
            cover_hashes: HashMap::new(),
            full_textures: LruMap::new(FULL_TEX_CACHE_CAP),
            row_textures: LruMap::new(ROW_TEX_CACHE_CAP),
            row_decode_inflight: HashSet::new(),
            row_decode_failed: HashSet::new(),
            row_decode_worker,
            row_tex_key: (0, 0),
            cover_generation,
            theme_applied: false,
            layout_cache,
            cached_groups: Vec::new(),
            cached_groups_gen: u64::MAX,
            close_saved: false,
            center: CenterTab::Library,
            followed_playlist: false,
            open_artists: HashSet::new(),
            open_albums: HashSet::new(),
            folds_ready: false,
            viz_levels: [0.0; BANDS],
            viz_last_frame: None,
            lib_selected: HashSet::new(),
            lib_anchor: None,
            chosen_selected: HashSet::new(),
            chosen_anchor: None,
            chosen_playlist_id: None,
            context_menu: None,
            modal: None,
            playlist_drag: None,
            _tray: tray,
            tray_rx,
        }
    }

    fn theme(&self, ctx: &egui::Context) {
        let window = self.player.config.block("window");
        let bg = window
            .and_then(|block| paint_color(block, "background"))
            .unwrap_or(rgb(0x1e, 0x1a, 0x16));
        let text =
            window.and_then(|block| paint_color(block, "color")).unwrap_or(rgb(0xf3, 0xe6, 0xd0));
        let accent =
            window.and_then(|block| paint_color(block, "accent")).unwrap_or(rgb(0xff, 0x9f, 0x1c));
        let mut style = (*ctx.global_style()).clone();
        style.visuals = factorio_visuals(bg, text, accent);
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(10.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        ctx.set_global_style(style);
    }

    fn visualizer_visible(&self) -> bool {
        self.center == CenterTab::Signal
            || self.player.config.block("visualizer").is_some_and(config::visible)
    }

    fn update_visualizer(&mut self) -> bool {
        let now = Instant::now();
        let dt = self
            .viz_last_frame
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(0.001, 0.1);
        self.viz_last_frame = Some(now);
        if !self.visualizer_visible() {
            return false;
        }
        let target = if self.player.is_playing() {
            self.player.levels()
        } else {
            [0.0; BANDS]
        };
        let attack = 1.0 - (-dt / 0.028).exp();
        let release = 1.0 - (-dt / 0.16).exp();
        let mut any_nonzero = false;
        for i in 0..BANDS {
            let cur = self.viz_levels[i];
            let tgt = target[i];
            let alpha = if tgt > cur {
                attack
            } else {
                release
            };
            let next = cur + (tgt - cur) * alpha;
            self.viz_levels[i] = if next < 0.0005 {
                0.0
            } else {
                next
            };
            if self.viz_levels[i] > 0.0 {
                any_nonzero = true;
            }
        }
        self.player.is_playing() || any_nonzero
    }

    fn open_settings(&mut self) {
        self.settings_snapshot = Some(SettingsSnapshot {
            music_dir: self.player.config.music_dir.clone(),
            thumb_size: self.player.config.thumb_size,
            thumb_blur: self.player.config.thumb_blur,
        });
        self.music_draft = self
            .player
            .config
            .music_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.thumb_size_draft = format!("{}", self.player.config.thumb_size.round() as i32);
        self.thumb_blur_draft = format_blur(self.player.config.thumb_blur);
        self.settings_open = true;
        self.context_menu = None;
    }

    fn cancel_settings(&mut self) {
        if let Some(snap) = self.settings_snapshot.take() {
            self.player.set_thumb_size(snap.thumb_size);
            self.player.set_thumb_blur(snap.thumb_blur);
            self.music_draft =
                snap.music_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
            self.thumb_size_draft = format!("{}", snap.thumb_size.round() as i32);
            self.thumb_blur_draft = format_blur(snap.thumb_blur);
        }
        self.settings_open = false;
    }

    fn save_settings(&mut self) {
        if let Ok(parsed) = self.thumb_size_draft.trim().replace(',', ".").parse::<f32>() {
            self.player.set_thumb_size(parsed.round());
        }
        if let Ok(parsed) = self.thumb_blur_draft.trim().replace(',', ".").parse::<f32>() {
            self.player.set_thumb_blur((parsed * 10.0).round() / 10.0);
        }
        self.thumb_size_draft = format!("{}", self.player.config.thumb_size.round() as i32);
        self.thumb_blur_draft = format_blur(self.player.config.thumb_blur);
        self.player.set_music_dir(&self.music_draft);
        self.player.commit_settings();
        self.settings_snapshot = None;
        self.settings_open = false;
    }

    fn store_window(&mut self, ctx: &egui::Context) {
        let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        if maximized {
            return;
        }
        if let Some(rect) = ctx.input(|input| input.viewport().inner_rect) {
            self.player.remember_window(rect.width(), rect.height());
        }
    }
}

impl eframe::App for KaltVoxApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut tray_changed = false;
        while let Ok(cmd) = self.tray_rx.try_recv() {
            tray_changed = true;
            match cmd {
                crate::tray::TrayCommand::ShowOrFocus => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::tray::TrayCommand::PlayPause => self.player.toggle_play(),
                crate::tray::TrayCommand::Prev => self.player.prev_track(),
                crate::tray::TrayCommand::Next => self.player.next_track(),
                crate::tray::TrayCommand::Quit => {
                    if !self.close_saved {
                        self.store_window(ctx);
                        self.player.save();
                        self.close_saved = true;
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        let mut changed = self.player.poll() || tray_changed;
        let current_decode_gen = self.row_decode_worker.current_gen();
        let mut received = 0usize;
        let mut applied = 0usize;
        loop {
            match self.row_decode_worker.rx.try_recv() {
                Ok(done) => {
                    received += 1;
                    if done.gen == current_decode_gen {
                        self.row_decode_inflight.remove(&done.hash);
                        match done.image {
                            Some(color) => {
                                let tex = ctx.load_texture(
                                    "kaltvox-row-cover",
                                    color,
                                    egui::TextureOptions::LINEAR,
                                );
                                self.row_textures.insert(done.hash, tex);
                                self.row_decode_failed.remove(&done.hash);
                                changed = true;
                            }
                            None => {
                                self.row_decode_failed.insert(done.hash);
                            }
                        }
                        applied += 1;
                    }
                    if applied >= ROW_DECODE_APPLY_CAP || received >= ROW_DECODE_RECV_CAP {
                        ctx.request_repaint();
                        break;
                    }
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        let viz_active = self.update_visualizer();
        self.sync_cover(ctx);
        if !self.theme_applied {
            self.theme(ctx);
            self.theme_applied = true;
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.playlist_drag.is_some() {
                self.playlist_drag = None;
            } else if self.modal.is_some() {
                self.modal = None;
            } else if self.context_menu.is_some() {
                self.context_menu = None;
            } else if self.settings_open {
                self.cancel_settings();
            } else {
                self.lib_selected.clear();
                self.chosen_selected.clear();
            }
        }
        if !ctx.egui_wants_keyboard_input()
            && self.modal.is_none()
            && !self.settings_open
            && ctx.input(|input| input.key_pressed(egui::Key::Space))
        {
            self.player.toggle_play();
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.close_saved {
            self.store_window(ctx);
            self.player.save();
            self.close_saved = true;
        }
        let minimized = ctx.input(|input| input.viewport().minimized.unwrap_or(false));
        if !minimized
            && (changed
                || viz_active
                || !self.player.library_ready()
                || donut_test_mode()
                || self.playlist_drag.is_some())
        {
            ctx.request_repaint();
        } else if self.player.is_playing() && !minimized {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let bg = self.layout_cache.window_bg;
        let screen = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(0.0))
            .show(ui, |ui| {
                let screen = ui.max_rect();
                resize_edges(ui.ctx(), screen);
                for index in 0..self.layout_cache.blocks.len() {
                    let placed = config::place(
                        &self.layout_cache.blocks[index].block,
                        screen.width(),
                        screen.height(),
                    );
                    let rect = Rect::from_min_size(
                        screen.min + Vec2::new(placed.x, placed.y),
                        Vec2::new(placed.w, placed.h),
                    );
                    self.draw_parsed_block(ui, index, false, rect, screen);
                }
                screen
            })
            .inner;
        self.draw_settings_overlay(ui.ctx(), screen);
        self.draw_context_menu(ui.ctx(), screen);
        self.draw_modal(ui.ctx(), screen);
        self.player.flush_thumb_requests();
    }
}

impl KaltVoxApp {
    fn sync_cover(&mut self, ctx: &egui::Context) {
        if self.cover_generation != self.player.cover_generation() {
            self.cover_hashes.clear();
            self.full_textures.clear();
            self.row_textures.clear();
            self.row_decode_inflight.clear();
            self.row_decode_failed.clear();
            self.row_decode_worker.bump_gen();
            self.cover = None;
            self.cover_for = None;
            self.lib_selected.clear();
            self.lib_anchor = None;
            self.chosen_selected.clear();
            self.chosen_anchor = None;
            self.chosen_playlist_id = None;
            self.context_menu = None;
            self.modal = None;
            self.cover_generation = self.player.cover_generation();
        }
        for key in self.player.take_invalidated_covers() {
            self.cover_hashes.remove(&key);
            if self.cover_for.as_deref() == Some(key.as_str()) {
                self.cover = None;
                self.cover_for = None;
            }
        }
        let path =
            self.player.current_track().map(|track| track.path.to_string_lossy().into_owned());
        if self.cover_for == path
            && path.as_deref().is_none_or(|p| {
                self.cover_hashes.get(p).is_some_and(|h| h.is_none() || self.cover.is_some())
            })
        {
            return;
        }
        self.cover_for = path.clone();
        self.cover = path.and_then(|p| self.cover_for_path(ctx, &p));
    }

    fn draw_parsed_block(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        is_settings: bool,
        rect: Rect,
        screen: Rect,
    ) {
        if rect.width() < 4.0 || rect.height() < 4.0 {
            return;
        }
        let (
            name,
            opacity,
            bg,
            text,
            border_px,
            border_color,
            accent,
            font_size,
            header_h,
            header_bg,
            header_fg,
            title_upper,
            pad,
        ) = {
            let pb_opt = if is_settings {
                self.layout_cache.settings_block.as_ref()
            } else {
                self.layout_cache.blocks.get(index)
            };
            let Some(pb) = pb_opt else {
                return;
            };
            (
                pb.name.as_str(),
                pb.opacity,
                pb.bg,
                pb.text,
                pb.border_px,
                pb.border_color,
                pb.accent,
                pb.font_size,
                pb.header_h,
                pb.header_bg,
                pb.header_fg,
                pb.title_upper.as_str(),
                config::resolve_edges(&pb.block, "padding", rect.width(), rect.height()),
            )
        };
        let is_title_bar = name == "titleBar";
        let is_settings_panel = name == "settings";
        let is_track_tabs = name == "trackTabs";
        let title_owned = if is_title_bar {
            if is_settings {
                self.layout_cache
                    .settings_block
                    .as_ref()
                    .map(|b| b.title.clone())
                    .unwrap_or_default()
            } else {
                self.layout_cache.blocks.get(index).map(|b| b.title.clone()).unwrap_or_default()
            }
        } else {
            String::new()
        };
        let kind_tag = match name {
            "titleBar" => 1u8,
            "playlistDok" => 2,
            "tracksDok" => 3,
            "nowPlaying" => 4,
            "visualizer" => 5,
            "transport" => 6,
            "settings" => 7,
            _ => 0,
        };

        if is_track_tabs {
            let tracks_panel = self.layout_cache.tracks_panel_bg;
            let tracks_edge = self.layout_cache.tracks_panel_edge;
            let tracks_top = self
                .layout_cache
                .tracks_block
                .as_ref()
                .map(|item| screen.top() + config::place(item, screen.width(), screen.height()).y)
                .unwrap_or(rect.bottom());
            self.paint_track_tabs(
                ui,
                rect,
                tracks_top,
                tracks_panel,
                tracks_edge,
                TEXT_SECONDARY,
                AMBER,
            );
            return;
        }
        let painter = ui.painter();
        paint_plate(painter, rect, bg, border_color, border_px, opacity);
        let inner = rect.shrink(border_px);
        let mut close_settings_clicked = false;
        if header_h > 0.0 {
            let header = Rect::from_min_size(inner.min, Vec2::new(inner.width(), header_h));
            painter.rect_filled(header, CornerRadius::ZERO, mul(header_bg, opacity));
            painter.line_segment(
                [header.left_bottom(), header.right_bottom()],
                Stroke::new(1.0, mul(border_color, opacity)),
            );
            let header_font = (font_size - 1.0).clamp(11.0, 28.0);
            painter.text(
                header.left_center() + Vec2::new(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                title_upper,
                FontId::proportional(header_font),
                mul(header_fg, opacity),
            );
            if is_settings_panel {
                let close = Rect::from_min_size(
                    egui::pos2(header.right() - header_h, header.top()),
                    Vec2::splat(header_h),
                );
                let response =
                    ui.interact(close, ui.scope_id().with("settings-close"), Sense::click());
                paint_icon(painter, close.shrink(7.0), Icon::Close, mul(header_fg, opacity));
                if response.clicked() {
                    close_settings_clicked = true;
                }
            }
        }
        if close_settings_clicked {
            self.cancel_settings();
        }

        let content = Rect::from_min_max(
            egui::pos2(inner.left() + pad[3], inner.top() + header_h + pad[0]),
            egui::pos2(inner.right() - pad[1], inner.bottom() - pad[2]),
        );
        if content.width() < 4.0 || content.height() < 4.0 {
            return;
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(content)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(content);
        if opacity < 0.999 {
            child.set_opacity(opacity);
        }
        child
            .style_mut()
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(font_size));
        child
            .style_mut()
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(font_size));
        child.style_mut().visuals.override_text_color = Some(text);
        match kind_tag {
            1 => self.title_bar(&mut child, &title_owned, text, accent),
            2 => self.playlist_dock(&mut child, text, accent),
            3 => self.tracks_dock(&mut child, text, accent),
            4 => self.now_playing(&mut child, text, accent),
            5 => self.visualizer(&mut child, accent, border_color),
            6 => self.transport(&mut child, text, accent, border_color),
            7 => self.settings_panel(&mut child, text),
            _ => {}
        }
    }

    fn title_bar(&mut self, ui: &mut egui::Ui, title: &str, text: Color32, _accent: Color32) {
        let width = ui.available_width();
        let height = ui.available_height();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let drag = ui.interact(rect, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let maximized = ui.ctx().input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }

        let button = rect.height().min(28.0);
        let btn_y = rect.center().y - button * 0.5;
        let gear = Rect::from_min_size(egui::pos2(rect.left(), btn_y), Vec2::splat(button));
        let gear_response = ui.interact(gear, ui.scope_id().with("gear"), Sense::click());
        paint_button_face(ui.painter(), gear, &gear_response);
        paint_icon(ui.painter(), gear.shrink(7.0), Icon::Gear, TEXT_PRIMARY);
        if gear_response.clicked() {
            if self.settings_open {
                self.cancel_settings();
            } else {
                self.open_settings();
            }
        }
        gear_response.on_hover_text("Settings");

        let close =
            Rect::from_min_size(egui::pos2(rect.right() - button, btn_y), Vec2::splat(button));
        let max = close.translate(Vec2::new(-(button + 7.0), 0.0));
        let min = max.translate(Vec2::new(-(button + 7.0), 0.0));
        if chrome(ui, min, "min", Icon::Min, TEXT_PRIMARY) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if chrome(ui, max, "max", Icon::Max, TEXT_PRIMARY) {
            let maximized = ui.ctx().input(|input| input.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if chrome(ui, close, "close", Icon::Close, AMBER) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let notice = self.player.notice();
        let caption = if title.is_empty() {
            "KaltVox"
        } else {
            title
        };
        ui.painter().text(
            gear.right_center() + Vec2::new(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            caption,
            FontId::proportional(15.0),
            text,
        );
        if !notice.is_empty() {
            ui.painter().text(
                min.left_center() + Vec2::new(-10.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                notice,
                FontId::proportional(13.0),
                TEXT_SECONDARY,
            );
        }
    }

    fn playlist_dock(&mut self, ui: &mut egui::Ui, _text: Color32, _accent: Color32) {
        let ctx = ui.ctx().clone();
        let selected = self.player.selected();
        let detail = self.player.library().and_then(|lib| {
            let index = selected?;
            let list = lib.playlists.get(index)?;
            let covers: Vec<Option<String>> = list
                .entries
                .iter()
                .take(4)
                .map(|entry| {
                    lib.tracks.get(*entry).map(|track| track.path.to_string_lossy().into_owned())
                })
                .collect();
            let mut seconds = 0u64;
            for entry in &list.entries {
                if let Some(track) = lib.tracks.get(*entry) {
                    seconds += track.duration.as_secs();
                }
            }
            Some((list.name.clone(), list.entries.len(), seconds, covers))
        });
        let Some((name, count, seconds, covers)) = detail else {
            let rect = ui.available_rect_before_wrap();
            ui.allocate_rect(rect, Sense::hover());
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Choose playlist",
                FontId::proportional(16.0),
                TEXT_SECONDARY,
            );
            return;
        };
        let bounds = ui.available_rect_before_wrap();
        ui.allocate_rect(bounds, Sense::hover());
        let width = bounds.width();
        let gap = 6.0;
        let cell = ((width - 20.0 - gap) / 2.0).clamp(40.0, 126.0);
        let grid_w = cell * 2.0 + gap;
        let origin = egui::pos2(bounds.center().x - grid_w * 0.5, bounds.top() + 4.0);
        for slot in 0..4usize {
            let col = (slot % 2) as f32;
            let row = (slot / 2) as f32;
            let rect = Rect::from_min_size(
                origin + Vec2::new(col * (cell + gap), row * (cell + gap)),
                Vec2::splat(cell),
            );
            ui.painter().rect_filled(rect, CornerRadius::ZERO, SLOT_BG);
            if let Some(Some(path)) = covers.get(slot) {
                if let Some(texture) = self.cover_for_path(&ctx, path) {
                    paint_image_cover(ui.painter(), rect, &texture);
                }
            }
        }
        let grid_bottom = origin.y + cell * 2.0 + gap;
        let cx = bounds.center().x;
        let painter = ui.painter();
        painter.text(
            egui::pos2(cx, grid_bottom + 8.0),
            egui::Align2::CENTER_TOP,
            &name,
            FontId::proportional(22.0),
            TEXT_PRIMARY,
        );
        painter.text(
            egui::pos2(cx, grid_bottom + 38.0),
            egui::Align2::CENTER_TOP,
            format!("{count} треков  ·  {}", ru_span(seconds)),
            FontId::proportional(11.0),
            TEXT_MUTED,
        );
        let btn_cy = grid_bottom + 38.0 + 14.0 + 16.0 + 20.0;
        let btn_play = Rect::from_center_size(egui::pos2(cx, btn_cy), Vec2::splat(40.0));
        let btn_pencil =
            Rect::from_center_size(egui::pos2(cx - 20.0 - 18.0 - 15.0, btn_cy), Vec2::splat(30.0));
        let btn_more =
            Rect::from_center_size(egui::pos2(cx + 20.0 + 18.0 + 15.0, btn_cy), Vec2::splat(30.0));

        let pencil_resp = ui.interact(btn_pencil, ui.scope_id().with("pl-pencil"), Sense::click());
        paint_button_face(ui.painter(), btn_pencil, &pencil_resp);
        paint_icon(ui.painter(), btn_pencil.shrink(7.0), Icon::Pencil, TEXT_PRIMARY);

        let play_resp = ui.interact(btn_play, ui.scope_id().with("pl-play"), Sense::click());
        let play_fill = if play_resp.hovered() {
            AMBER
        } else {
            ACCENT
        };
        ui.painter().rect_filled(btn_play, CornerRadius::ZERO, play_fill);
        ui.painter().rect_stroke(
            btn_play,
            CornerRadius::ZERO,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        paint_icon(ui.painter(), btn_play.shrink(11.0), Icon::Play, DARK_INK);
        if play_resp.clicked() {
            self.center = CenterTab::Chosen;
            self.player.play_row(0);
        }

        let more_resp = ui.interact(btn_more, ui.scope_id().with("pl-more"), Sense::click());
        paint_button_face(ui.painter(), btn_more, &more_resp);
        paint_icon(ui.painter(), btn_more.shrink(7.0), Icon::More, TEXT_PRIMARY);
        if more_resp.clicked() {
            if let Some(pl_index) = selected {
                self.open_context_menu(
                    &ctx,
                    btn_more.left_bottom(),
                    ContextMenuKind::PlaylistItem {
                        playlist_index: pl_index,
                        playlist_name: name.clone(),
                    },
                );
            }
        }
    }

    fn tracks_dock(&mut self, ui: &mut egui::Ui, text: Color32, accent: Color32) {
        if donut_test_mode() {
            self.center = CenterTab::Library;
            self.scan_view(ui, accent);
            return;
        }
        self.follow_playlist();
        self.prepare_folds();
        let ctx = ui.ctx().clone();
        let muted = TEXT_MUTED;
        let playlist_name = self.player.library().and_then(|lib| {
            self.player
                .selected()
                .and_then(|index| lib.playlists.get(index).map(|list| list.name.clone()))
        });
        if self.center == CenterTab::Chosen && playlist_name.is_none() {
            self.center = CenterTab::Library;
        }
        match self.center {
            CenterTab::Library => self.library_tab(ui, &ctx, text, accent, muted),
            CenterTab::Playlists => self.playlists_tab(ui, text, accent, muted),
            CenterTab::Signal => self.visualizer(ui, accent, BORDER),
            CenterTab::Chosen => self.chosen_tab(ui, &ctx, text, accent, muted),
        }
    }

    fn library_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        text: Color32,
        accent: Color32,
        muted: Color32,
    ) {
        if !self.player.library_ready() {
            self.scan_view(ui, accent);
            return;
        }
        self.ensure_groups_cache();
        if self.cached_groups.is_empty() && self.player.library().is_none() {
            ui.add_space(6.0);
            ui.label(egui::RichText::new("Library").size(14.0).color(accent));
            ui.label(
                egui::RichText::new("Choose a music folder in Settings.").size(14.0).color(muted),
            );
            return;
        }
        let playing = self.player.playing_index();
        let groups = std::mem::take(&mut self.cached_groups);
        let mut lazy_visible_order: Option<Vec<usize>> = None;
        let compute_visible = |groups: &[ArtistGroup],
                               open_artists: &HashSet<String>,
                               open_albums: &HashSet<String>|
         -> Vec<usize> {
            groups
                .iter()
                .filter(|group| open_artists.contains(&group.artist))
                .flat_map(|group| {
                    group
                        .albums
                        .iter()
                        .filter(|album| open_albums.contains(&album.key))
                        .flat_map(|album| album.tracks.iter().copied())
                })
                .collect()
        };
        let mut pending_menu: Option<(egui::Pos2, ContextMenuKind)> = None;
        let scroll_vel_y = current_scroll_vel_y(ctx, "library-groups");
        ui.scope(|ui| {
            inertial_scroll_show(ui, "library-groups", [false, false], None, |ui| {
                let thumb_size = self.player.config.thumb_size.clamp(20.0, 96.0);
                let row_h = (thumb_size + 8.0).max(28.0);
                let (expand_top, expand_bottom) = if scroll_vel_y > 20.0 {
                    ((row_h * 10.0).max(320.0), (row_h * 32.0).max(960.0))
                } else if scroll_vel_y < -20.0 {
                    ((row_h * 32.0).max(960.0), (row_h * 10.0).max(320.0))
                } else {
                    ((row_h * 20.0).max(640.0), (row_h * 20.0).max(640.0))
                };
                let visible_clip = ui.clip_rect();
                let prefetch_clip = Rect::from_min_max(
                    egui::pos2(visible_clip.left(), visible_clip.top() - expand_top),
                    egui::pos2(visible_clip.right(), visible_clip.bottom() + expand_bottom),
                );
                let mut prefetch_candidates: Vec<(f32, usize)> = Vec::new();
                for group in &groups {
                    let artist_open = self.open_artists.contains(&group.artist);
                    let artist_resp = disclosure(ui, &group.label, artist_open, AMBER, true);
                    if artist_resp.clicked() {
                        if artist_open {
                            self.open_artists.remove(&group.artist);
                        } else {
                            self.open_artists.insert(group.artist.clone());
                        }
                    }
                    if artist_resp.secondary_clicked() {
                        let artist_tracks: Vec<usize> = group
                            .albums
                            .iter()
                            .flat_map(|album| album.tracks.iter().copied())
                            .collect();
                        if !artist_tracks.is_empty() {
                            let pos = artist_resp
                                .interact_pointer_pos()
                                .unwrap_or(artist_resp.rect.left_bottom());
                            pending_menu = Some((
                                pos,
                                ContextMenuKind::LibraryTracks {
                                    play_start: artist_tracks[0],
                                    tracks: artist_tracks,
                                    title: group.label.clone(),
                                    header: Some(group.label.clone()),
                                    single_library_track: false,
                                },
                            ));
                        }
                    }
                    if !artist_open {
                        continue;
                    }
                    for album in &group.albums {
                        let album_open = self.open_albums.contains(&album.key);
                        let album_resp =
                            disclosure(ui, &album.label, album_open, TEXT_SECONDARY, false);
                        if album_resp.clicked() {
                            if album_open {
                                self.open_albums.remove(&album.key);
                            } else {
                                self.open_albums.insert(album.key.clone());
                            }
                        }
                        if album_resp.secondary_clicked() && !album.tracks.is_empty() {
                            let pos = album_resp
                                .interact_pointer_pos()
                                .unwrap_or(album_resp.rect.left_bottom());
                            pending_menu = Some((
                                pos,
                                ContextMenuKind::LibraryTracks {
                                    play_start: album.tracks[0],
                                    tracks: album.tracks.clone(),
                                    title: album.label.clone(),
                                    header: Some(album.label.clone()),
                                    single_library_track: false,
                                },
                            ));
                        }
                        if !album_open {
                            continue;
                        }
                        for &index in &album.tracks {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_h),
                                Sense::click(),
                            );
                            if !prefetch_clip.intersects(rect) {
                                continue;
                            }
                            if !visible_clip.intersects(rect) {
                                let dist = if rect.top() >= visible_clip.bottom() {
                                    rect.top() - visible_clip.bottom()
                                } else {
                                    visible_clip.top() - rect.bottom()
                                };
                                prefetch_candidates.push((dist.max(0.0), index));
                                continue;
                            }
                            let Some(line) = self.track_line(index, playing) else {
                                continue;
                            };
                            let cover = self.row_cover_for_path(ctx, &line.path);
                            if ui.is_rect_visible(rect) {
                                let paint_rect = Rect::from_min_max(
                                    egui::pos2(rect.left() + 20.0, rect.top()),
                                    rect.max,
                                );
                                paint_covered_row(
                                    ui,
                                    paint_rect,
                                    &response,
                                    &line,
                                    cover.as_ref(),
                                    false,
                                    thumb_size,
                                    text,
                                    accent,
                                    muted,
                                );
                            }
                            if response.clicked() {
                                let (ctrl, shift) = ui.input(|i| {
                                    (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift)
                                });
                                if shift {
                                    if !ctrl {
                                        self.lib_selected.clear();
                                    }
                                    let visible_order =
                                        lazy_visible_order.get_or_insert_with(|| {
                                            compute_visible(
                                                &groups,
                                                &self.open_artists,
                                                &self.open_albums,
                                            )
                                        });
                                    if let (Some(a), Some(b)) = (
                                        self.lib_anchor.and_then(|anc| {
                                            visible_order.iter().position(|&t| t == anc)
                                        }),
                                        visible_order.iter().position(|&t| t == index),
                                    ) {
                                        for &t in &visible_order[a.min(b)..=a.max(b)] {
                                            self.lib_selected.insert(t);
                                        }
                                    } else {
                                        self.lib_selected.insert(index);
                                        self.lib_anchor = Some(index);
                                    }
                                } else if ctrl {
                                    if !self.lib_selected.remove(&index) {
                                        self.lib_selected.insert(index);
                                    }
                                    self.lib_anchor = Some(index);
                                } else {
                                    self.lib_selected.clear();
                                    self.lib_selected.insert(index);
                                    self.lib_anchor = Some(index);
                                    self.play_library_track(index);
                                }
                            }
                            if response.secondary_clicked() {
                                if !self.lib_selected.contains(&index) {
                                    self.lib_selected.clear();
                                    self.lib_selected.insert(index);
                                    self.lib_anchor = Some(index);
                                }
                                let visible_order = lazy_visible_order.get_or_insert_with(|| {
                                    compute_visible(&groups, &self.open_artists, &self.open_albums)
                                });
                                let mut tracks: Vec<usize> = visible_order
                                    .iter()
                                    .copied()
                                    .filter(|t| self.lib_selected.contains(t))
                                    .collect();
                                if tracks.is_empty() {
                                    tracks.push(index);
                                }
                                let len = tracks.len();
                                let (title, header, single_library_track) = if len == 1 {
                                    (line.title.clone(), None, true)
                                } else {
                                    let label = format!("Выбрано треков: {len}");
                                    (label.clone(), Some(label), false)
                                };
                                let pos = response
                                    .interact_pointer_pos()
                                    .unwrap_or(response.rect.left_bottom());
                                pending_menu = Some((
                                    pos,
                                    ContextMenuKind::LibraryTracks {
                                        tracks,
                                        play_start: index,
                                        title,
                                        header,
                                        single_library_track,
                                    },
                                ));
                            }
                        }
                    }
                }
                if !prefetch_candidates.is_empty() {
                    prefetch_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let prefetch_paths: Vec<String> = self
                        .player
                        .library()
                        .map(|lib| {
                            prefetch_candidates
                                .iter()
                                .filter_map(|&(_, idx)| {
                                    lib.tracks
                                        .get(idx)
                                        .map(|t| t.path.to_string_lossy().into_owned())
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    self.prefetch_row_covers_batch(ctx, &prefetch_paths);
                }
            });
        });
        self.cached_groups = groups;
        if let Some((pos, kind)) = pending_menu {
            self.open_context_menu(ctx, pos, kind);
        }
    }

    fn playlists_tab(&mut self, ui: &mut egui::Ui, text: Color32, accent: Color32, muted: Color32) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let btn_w = 72.0;
            let gap = 8.0;
            let input_w = (ui.available_width() - btn_w - gap).max(40.0);
            let edit = egui::TextEdit::singleline(&mut self.playlist_name)
                .desired_width(input_w)
                .min_size(Vec2::new(input_w, 26.0))
                .hint_text("New playlist");
            let response = ui.add(edit);
            let submit =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let create_clicked =
                ui.add_sized(Vec2::new(btn_w, 26.0), egui::Button::new("Create")).clicked();
            if create_clicked || submit {
                let name = self.playlist_name.trim().to_string();
                if !name.is_empty() {
                    self.player.create_playlist(&name);
                    if self.player.status.is_empty() {
                        self.playlist_name.clear();
                        self.center = CenterTab::Chosen;
                    }
                }
            }
        });
        ui.add_space(6.0);
        let rows: Vec<(usize, String, usize)> = self
            .player
            .library()
            .map(|lib| {
                lib.playlists
                    .iter()
                    .enumerate()
                    .map(|(index, list)| (index, list.name.clone(), list.entries.len()))
                    .collect()
            })
            .unwrap_or_default();
        let selected = self.player.selected();
        let mut pending_menu: Option<(egui::Pos2, ContextMenuKind)> = None;
        ui.scope(|ui| {
            inertial_scroll_show(ui, "playlist-tab", [false, false], None, |ui| {
                if rows.is_empty() {
                    ui.label(egui::RichText::new("Choose playlist").color(muted));
                }
                for (index, name, count) in rows {
                    let resp = list_row(
                        ui,
                        &name,
                        &count.to_string(),
                        selected == Some(index),
                        text,
                        accent,
                        muted,
                    );
                    if resp.clicked() {
                        self.player.select_playlist(Some(index));
                        self.center = CenterTab::Chosen;
                    }
                    if resp.secondary_clicked() {
                        let pos = resp.interact_pointer_pos().unwrap_or(resp.rect.left_bottom());
                        pending_menu = Some((
                            pos,
                            ContextMenuKind::PlaylistItem {
                                playlist_index: index,
                                playlist_name: name,
                            },
                        ));
                    }
                }
            });
        });
        if let Some((pos, kind)) = pending_menu {
            self.open_context_menu(&ctx, pos, kind);
        }
    }

    fn chosen_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        text: Color32,
        accent: Color32,
        muted: Color32,
    ) {
        if self.chosen_playlist_id != self.player.selected() {
            self.chosen_playlist_id = self.player.selected();
            self.chosen_selected.clear();
            self.chosen_anchor = None;
            self.playlist_drag = None;
            reset_scroll_inertia(ctx, "chosen-tracks");
        }
        let len = self.player.sidebar().len();
        self.chosen_selected.retain(|&row| row < len);
        if self.chosen_anchor.is_some_and(|anc| anc >= len) {
            self.chosen_anchor = None;
        }
        if let Some(drag) = &self.playlist_drag {
            if Some(drag.playlist_index) != self.player.selected()
                || drag.rows.iter().any(|&r| r >= len)
            {
                self.playlist_drag = None;
            }
        }
        if len == 0 {
            ui.label(egui::RichText::new("Choose playlist").color(muted));
            return;
        }
        let playing = self.player.playing_index();
        let thumb_size = self.player.config.thumb_size.clamp(20.0, 96.0);
        let row_h = (thumb_size + 8.0).max(40.0);
        let mut pending_menu: Option<(egui::Pos2, ContextMenuKind)> = None;
        let mut visible_rects: Vec<(usize, Rect)> = Vec::new();
        let mut start_drag: Option<(usize, String)> = None;
        let active_drag_rows: HashSet<usize> = self
            .playlist_drag
            .as_ref()
            .map(|d| d.rows.iter().copied().collect())
            .unwrap_or_default();

        let scroll_vel_y = current_scroll_vel_y(ctx, "chosen-tracks");
        let scroll_out = ui.scope(|ui| {
            inertial_scroll_show_rows(ui, "chosen-tracks", row_h, len, |ui, row_range| {
                if let Some(lib) = self.player.library() {
                    let visible_paths: Vec<String> = row_range
                        .clone()
                        .filter_map(|row| {
                            let &idx = self.player.sidebar().get(row)?;
                            lib.tracks.get(idx).map(|t| t.path.to_string_lossy().into_owned())
                        })
                        .collect();
                    let visible_refs: Vec<&std::path::Path> =
                        visible_paths.iter().map(|s| std::path::Path::new(s.as_str())).collect();
                    self.player.prefetch_thumbnails(&visible_refs);
                }
                for row in row_range.clone() {
                    let line = {
                        let Some(lib) = self.player.library() else {
                            continue;
                        };
                        let Some(&track_index) = self.player.sidebar().get(row) else {
                            continue;
                        };
                        let Some(track) = lib.tracks.get(track_index) else {
                            continue;
                        };
                        TrackLine {
                            title: track.display_title().to_string(),
                            artist: author_line(&track.artist),
                            time: clock(track.duration.as_secs_f64()),
                            path: track.path.to_string_lossy().into_owned(),
                            playing: playing == Some(track_index),
                            selected: self.chosen_selected.contains(&row),
                        }
                    };
                    let cover = self.row_cover_for_path(ctx, &line.path);
                    let resp = covered_row_draggable(
                        ui,
                        &line,
                        cover.as_ref(),
                        true,
                        thumb_size,
                        text,
                        accent,
                        muted,
                    );
                    visible_rects.push((row, resp.rect));
                    if active_drag_rows.contains(&row) {
                        ui.painter().rect_filled(
                            resp.rect,
                            CornerRadius::ZERO,
                            Color32::from_black_alpha(95),
                        );
                    }
                    if resp.drag_started_by(egui::PointerButton::Primary) {
                        start_drag = Some((row, line.title.clone()));
                    }
                    if resp.clicked() && self.playlist_drag.is_none() {
                        let (ctrl, shift) = ui.input(|i| {
                            (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift)
                        });
                        if shift {
                            if !ctrl {
                                self.chosen_selected.clear();
                            }
                            if let Some(anchor) = self.chosen_anchor.filter(|&a| a < len) {
                                for r in anchor.min(row)..=anchor.max(row) {
                                    self.chosen_selected.insert(r);
                                }
                            } else {
                                self.chosen_selected.insert(row);
                                self.chosen_anchor = Some(row);
                            }
                        } else if ctrl {
                            if !self.chosen_selected.remove(&row) {
                                self.chosen_selected.insert(row);
                            }
                            self.chosen_anchor = Some(row);
                        } else {
                            self.chosen_selected.clear();
                            self.chosen_selected.insert(row);
                            self.chosen_anchor = Some(row);
                            self.player.play_row(row);
                        }
                    }
                    if resp.secondary_clicked() {
                        if !self.chosen_selected.contains(&row) {
                            self.chosen_selected.clear();
                            self.chosen_selected.insert(row);
                            self.chosen_anchor = Some(row);
                        }
                        let mut rows: Vec<usize> =
                            self.chosen_selected.iter().copied().filter(|&r| r < len).collect();
                        rows.sort_unstable();
                        if rows.is_empty() {
                            rows.push(row);
                        }
                        let pos = resp.interact_pointer_pos().unwrap_or(resp.rect.left_bottom());
                        pending_menu = Some((
                            pos,
                            ContextMenuKind::PlaylistTracks {
                                rows,
                                clicked_row: row,
                            },
                        ));
                    }
                }
                let (above, below) = if scroll_vel_y > 20.0 {
                    (12usize, 40usize)
                } else if scroll_vel_y < -20.0 {
                    (40usize, 12usize)
                } else {
                    (24usize, 24usize)
                };
                let prefetch_rows: Vec<usize> = if scroll_vel_y >= 0.0 {
                    (row_range.end..(row_range.end + below).min(len))
                        .chain((row_range.start.saturating_sub(above)..row_range.start).rev())
                        .collect()
                } else {
                    (row_range.start.saturating_sub(above)..row_range.start)
                        .rev()
                        .chain(row_range.end..(row_range.end + below).min(len))
                        .collect()
                };
                let prefetch_paths: Vec<String> = self
                    .player
                    .library()
                    .map(|lib| {
                        prefetch_rows
                            .into_iter()
                            .filter_map(|row| {
                                let &idx = self.player.sidebar().get(row)?;
                                lib.tracks.get(idx).map(|t| t.path.to_string_lossy().into_owned())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.prefetch_row_covers_batch(ctx, &prefetch_paths);
            })
        });
        let viewport = scroll_out.inner.inner_rect;

        if let (Some((row, title)), Some(playlist_index)) = (start_drag, self.player.selected()) {
            if !self.chosen_selected.contains(&row) {
                self.chosen_selected.clear();
                self.chosen_selected.insert(row);
                self.chosen_anchor = Some(row);
            }
            let mut rows: Vec<usize> =
                self.chosen_selected.iter().copied().filter(|&r| r < len).collect();
            rows.sort_unstable();
            if rows.is_empty() {
                rows.push(row);
            }
            let label = if rows.len() == 1 {
                title
            } else {
                format!("Переместить треков: {}", rows.len())
            };
            self.playlist_drag = Some(PlaylistDrag {
                playlist_index,
                rows,
                label,
            });
        }

        if self.playlist_drag.is_some() {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            let pointer_pos =
                ui.input(|i| i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()));
            let mut drop_slot: Option<(usize, f32)> = None;
            if let Some(pos) = pointer_pos {
                if viewport.expand(12.0).contains(pos) && !visible_rects.is_empty() {
                    if let Some(&(first_row, first_rect)) = visible_rects.first() {
                        if pos.y < first_rect.top() {
                            drop_slot = Some((first_row, first_rect.top()));
                        }
                    }
                    if drop_slot.is_none() {
                        for &(row, r) in &visible_rects {
                            if pos.y >= r.top() && pos.y <= r.bottom() {
                                if pos.y < r.center().y {
                                    drop_slot = Some((row, r.top()));
                                } else {
                                    drop_slot = Some((row + 1, r.bottom()));
                                }
                                break;
                            }
                        }
                    }
                    if drop_slot.is_none() {
                        if let Some(&(last_row, last_rect)) = visible_rects.last() {
                            if pos.y > last_rect.bottom() {
                                drop_slot = Some((last_row + 1, last_rect.bottom()));
                            }
                        }
                    }
                }

                if let Some((_, line_y)) = drop_slot {
                    let y = line_y.clamp(viewport.top() + 1.0, viewport.bottom() - 1.0);
                    let painter = ui.painter().with_clip_rect(viewport);
                    painter.line_segment(
                        [
                            egui::pos2(viewport.left() + 6.0, y),
                            egui::pos2(viewport.right() - 6.0, y),
                        ],
                        Stroke::new(2.0, AMBER),
                    );
                    painter.rect_filled(
                        Rect::from_center_size(
                            egui::pos2(viewport.left() + 6.0, y),
                            Vec2::splat(6.0),
                        ),
                        CornerRadius::ZERO,
                        AMBER,
                    );
                    painter.rect_filled(
                        Rect::from_center_size(
                            egui::pos2(viewport.right() - 6.0, y),
                            Vec2::splat(6.0),
                        ),
                        CornerRadius::ZERO,
                        AMBER,
                    );
                }

                if let Some(drag) = &self.playlist_drag {
                    let badge_text = format!("⇅ {}", drag.label);
                    egui::Area::new(egui::Id::unique("kaltvox-playlist-drag-badge"))
                        .order(egui::Order::Tooltip)
                        .interactable(false)
                        .fixed_pos(pos + Vec2::new(14.0, 14.0))
                        .constrain(true)
                        .show(ctx, |ui| {
                            egui::Frame::new()
                                .fill(HEADER_BG)
                                .stroke(Stroke::new(1.0, AMBER))
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(badge_text)
                                            .size(12.0)
                                            .color(TEXT_PRIMARY),
                                    );
                                });
                        });
                }
            }

            if ui.input(|i| !i.pointer.primary_down()) {
                if let Some(drag) = self.playlist_drag.take() {
                    if let Some((slot, _)) = drop_slot {
                        if let Some(new_rows) = self.player.move_sidebar_rows(&drag.rows, slot) {
                            self.chosen_selected = new_rows.iter().copied().collect();
                            self.chosen_anchor = new_rows.first().copied();
                        }
                    }
                }
            }
        }

        if let Some((pos, kind)) = pending_menu {
            self.open_context_menu(ctx, pos, kind);
        }
    }

    fn scan_view(&self, ui: &mut egui::Ui, _accent: Color32) {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let time = ui.input(|input| input.time);
        let painter = ui.painter();

        let (top_label, progress): (&str, Option<(usize, usize)>) =
            if cfg!(feature = "test_donat_scan") {
                let done = ((time * 40.0) as usize) % 401;
                ("Scanning…", Some((done, 400)))
            } else if cfg!(feature = "test_donat_read_cache") {
                ("Reading cache…", None)
            } else {
                match self.player.scan_progress() {
                    Some((done, total)) if total > 0 => ("Scanning…", Some((done, total))),
                    _ => ("Reading cache…", None),
                }
            };

        let bottom_label = if let Some((done, total)) = progress {
            format!("{done} из {total}")
        } else {
            "Reading cache…".to_string()
        };

        let title_galley =
            painter.layout_no_wrap(top_label.to_string(), FontId::proportional(14.0), AMBER);
        let caption_galley =
            painter.layout_no_wrap(bottom_label, FontId::proportional(12.0), TEXT_SECONDARY);

        let probe_row = "@".repeat(DONUT_COLS);
        let probe_col = std::iter::repeat_n("@", DONUT_ROWS).collect::<Vec<_>>().join("\n");
        let base_font = FontId::monospace(DONUT_BASE_FONT);
        let grid_w_base =
            painter.layout_no_wrap(probe_row.clone(), base_font.clone(), AMBER).size().x;
        let grid_h_base = painter.layout_no_wrap(probe_col.clone(), base_font, AMBER).size().y;

        let layout = compute_scan_layout(
            rect,
            title_galley.size().y,
            caption_galley.size().y,
            grid_w_base,
            grid_h_base,
        );

        let title_pos = egui::pos2(rect.center().x - title_galley.size().x * 0.5, layout.title_top);
        painter.galley(title_pos, title_galley, AMBER);

        if layout.donut_rect.width() >= 16.0 && layout.donut_rect.height() >= 16.0 {
            let mut font_size = layout.font_size;
            let (mut grid_w, mut grid_h) = if font_size < DONUT_BASE_FONT - 0.001 {
                let fid = FontId::monospace(font_size);
                (
                    painter.layout_no_wrap(probe_row.clone(), fid.clone(), AMBER).size().x,
                    painter.layout_no_wrap(probe_col.clone(), fid, AMBER).size().y,
                )
            } else {
                (grid_w_base, grid_h_base)
            };
            let avail_w = (layout.donut_rect.width() - 4.0).max(1.0);
            let avail_h = (layout.donut_rect.height() - 4.0).max(1.0);
            if (grid_w > avail_w || grid_h > avail_h) && font_size > DONUT_MIN_FONT {
                let adjust = (avail_w / grid_w.max(1.0)).min(avail_h / grid_h.max(1.0));
                font_size = (font_size * adjust * 0.98).clamp(DONUT_MIN_FONT, DONUT_BASE_FONT);
                let fid = FontId::monospace(font_size);
                grid_w = painter.layout_no_wrap(probe_row, fid.clone(), AMBER).size().x;
                grid_h = painter.layout_no_wrap(probe_col, fid, AMBER).size().y;
            }
            let cell_h = grid_h / DONUT_ROWS as f32;
            let cell_w = (grid_w / DONUT_COLS as f32).max(0.01);
            let char_aspect = (cell_h / cell_w) as f64;
            let donut = ascii_donut_with_aspect(time, char_aspect);
            let donut_galley = painter.layout_no_wrap(donut, FontId::monospace(font_size), AMBER);
            let origin = egui::pos2(
                layout.donut_rect.center().x - grid_w * 0.5,
                layout.donut_rect.center().y - grid_h * 0.5,
            );
            painter.with_clip_rect(layout.donut_rect).galley(origin, donut_galley, AMBER);
        }

        let bar_rect = layout.bar_rect;
        painter.rect_filled(bar_rect, CornerRadius::ZERO, SLOT_BG);
        let inner = bar_rect.shrink(1.0);
        if let Some((done, total)) = progress {
            let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
            let fill =
                Rect::from_min_size(inner.min, Vec2::new(inner.width() * frac, inner.height()));
            painter.rect_filled(fill, CornerRadius::ZERO, ACCENT);
        } else {
            let t = ((time * 0.7).sin() * 0.5 + 0.5) as f32;
            let seg_w = inner.width() * 0.25;
            let seg_x = inner.left() + (inner.width() - seg_w) * t;
            painter.rect_filled(
                Rect::from_min_size(
                    egui::pos2(seg_x, inner.top()),
                    Vec2::new(seg_w, inner.height()),
                ),
                CornerRadius::ZERO,
                ACCENT,
            );
        }
        painter.rect_stroke(
            bar_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        let caption_pos =
            egui::pos2(rect.center().x - caption_galley.size().x * 0.5, layout.caption_top);
        painter.galley(caption_pos, caption_galley, TEXT_SECONDARY);
    }

    fn now_playing(&mut self, ui: &mut egui::Ui, _text: Color32, _accent: Color32) {
        let bounds = ui.available_rect_before_wrap();
        ui.allocate_rect(bounds, Sense::hover());
        let side = (bounds.width() - 16.0).clamp(80.0, 240.0);
        let art = Rect::from_min_size(
            egui::pos2(bounds.center().x - side * 0.5, bounds.top()),
            Vec2::splat(side),
        );
        let painter = ui.painter();
        painter.rect_filled(art, CornerRadius::ZERO, SLOT_BG);
        painter.rect_stroke(
            art,
            CornerRadius::ZERO,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        if let Some(texture) = &self.cover {
            paint_image_cover(painter, art.shrink(1.0), texture);
        } else {
            let mark = if let Some(track) = self.player.current_track() {
                player::cover_color(&track.path.to_string_lossy())
            } else {
                [0xe0, 0x7a, 0x5f]
            };
            let swatch_side = (side * 0.25).min(60.0);
            painter.rect_filled(
                Rect::from_center_size(art.center(), Vec2::splat(swatch_side)),
                CornerRadius::ZERO,
                Color32::from_rgb(mark[0], mark[1], mark[2]),
            );
        }
        let title = self
            .player
            .current_track()
            .map(|track| track.display_title().to_string())
            .unwrap_or_else(|| "Nothing playing".into());
        let meta = self.player.current_track().map(player::meta_line).unwrap_or_default();
        painter.text(
            egui::pos2(bounds.left() + 2.0, art.bottom() + 10.0),
            egui::Align2::LEFT_TOP,
            title,
            FontId::proportional(14.0),
            TEXT_PRIMARY,
        );
        if !meta.is_empty() {
            painter.text(
                egui::pos2(bounds.left() + 2.0, art.bottom() + 34.0),
                egui::Align2::LEFT_TOP,
                meta,
                FontId::proportional(12.0),
                TEXT_MUTED,
            );
        }
        let button = Rect::from_min_size(
            egui::pos2(bounds.left() + 2.0, bounds.bottom() - 28.0),
            Vec2::splat(28.0),
        );
        let response = ui.interact(button, ui.scope_id().with("add-playing"), Sense::click());
        paint_button_face(painter, button, &response);
        paint_icon(painter, button.shrink(7.0), Icon::Plus, TEXT_PRIMARY);
        if response.clicked() {
            self.player.add_playing();
        }
    }

    fn visualizer(&mut self, ui: &mut egui::Ui, accent: Color32, track: Color32) {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), ui.available_height()),
            Sense::hover(),
        );
        let show_labels = rect.height() > 64.0;
        let label_h = if show_labels {
            18.0
        } else {
            0.0
        };
        let bars_rect = Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right(), (rect.bottom() - label_h).max(rect.top() + 8.0)),
        );
        let painter = ui.painter();
        let gap = 4.0;
        let count = BANDS as f32;
        let bar_w = ((bars_rect.width() - gap * (count - 1.0)) / count).max(1.0);
        let min_h = 6.0_f32.min(bars_rect.height());
        let font = FontId::proportional(10.0);
        let mut last_label_right = f32::NEG_INFINITY;

        for (index, &level) in self.viz_levels.iter().enumerate() {
            let x = bars_rect.left() + index as f32 * (bar_w + gap);
            let slot = Rect::from_min_size(
                egui::pos2(x, bars_rect.top()),
                Vec2::new(bar_w, bars_rect.height()),
            );
            painter.rect_filled(slot, CornerRadius::ZERO, track);
            let height = min_h + (bars_rect.height() - min_h) * level.clamp(0.0, 1.0);
            let fill = Rect::from_min_size(
                egui::pos2(x, bars_rect.bottom() - height),
                Vec2::new(bar_w, height),
            );
            painter.rect_filled(fill, CornerRadius::ZERO, accent);

            if show_labels {
                let cx = slot.center().x;
                let text = format_freq_label(audio::band_center_hz(index));
                let galley = painter.layout_no_wrap(text, font.clone(), TEXT_MUTED);
                let text_w = galley.size().x;
                let left = cx - text_w * 0.5;
                let fits_bounds = left >= rect.left() - 2.0 && left + text_w <= rect.right() + 2.0;
                if fits_bounds && (index == 0 || left >= last_label_right + 4.0) {
                    painter.line_segment(
                        [
                            egui::pos2(cx, bars_rect.bottom() + 1.0),
                            egui::pos2(cx, bars_rect.bottom() + 3.0),
                        ],
                        Stroke::new(1.0, SCROLL_THUMB),
                    );
                    painter.galley(egui::pos2(left, bars_rect.bottom() + 4.0), galley, TEXT_MUTED);
                    last_label_right = left + text_w;
                }
            }
        }

        let overlay_open =
            self.settings_open || self.modal.is_some() || self.context_menu.is_some();
        if !overlay_open {
            if let Some(pos) = response.hover_pos() {
                if bars_rect.contains(pos) {
                    let band = (((pos.x - bars_rect.left()) / (bar_w + gap)).floor() as isize)
                        .clamp(0, (BANDS - 1) as isize) as usize;
                    let tooltip = format_freq_tooltip(audio::band_center_hz(band));
                    egui::Tooltip::always_open(
                        ui.ctx().clone(),
                        ui.layer_id(),
                        ui.scope_id().with("viz-freq-tip"),
                        pos + Vec2::new(12.0, -24.0),
                    )
                    .show(|ui| {
                        ui.label(egui::RichText::new(tooltip).size(12.0).color(AMBER));
                    });
                }
            }
        }
    }

    fn transport(&mut self, ui: &mut egui::Ui, _text: Color32, accent: Color32, _track: Color32) {
        let bounds = ui.available_rect_before_wrap();
        ui.allocate_rect(bounds, Sense::hover());
        let cy = bounds.center().y;
        let (pos, dur) = self.player.timeline();
        let playing = self.player.is_playing();
        let remain = if dur > 0.0 {
            dur - pos
        } else {
            0.0
        };

        let btn_size = 32.0;
        let btn_gap = 8.0;
        let prev_rect = Rect::from_center_size(
            egui::pos2(bounds.left() + 6.0 + btn_size * 0.5, cy),
            Vec2::splat(btn_size),
        );
        let play_rect = prev_rect.translate(Vec2::new(btn_size + btn_gap, 0.0));
        let next_rect = play_rect.translate(Vec2::new(btn_size + btn_gap, 0.0));

        let prev_resp = ui.interact(prev_rect, ui.scope_id().with("tr-prev"), Sense::click());
        paint_button_face(ui.painter(), prev_rect, &prev_resp);
        paint_icon(ui.painter(), prev_rect.shrink(8.0), Icon::Prev, TEXT_PRIMARY);
        if prev_resp.clicked() {
            self.player.prev_track();
        }

        let play_resp = ui.interact(play_rect, ui.scope_id().with("tr-play"), Sense::click());
        paint_button_face(ui.painter(), play_rect, &play_resp);
        paint_icon(
            ui.painter(),
            play_rect.shrink(8.0),
            if playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            accent,
        );
        if play_resp.clicked() {
            self.player.toggle_play();
        }

        let next_resp = ui.interact(next_rect, ui.scope_id().with("tr-next"), Sense::click());
        paint_button_face(ui.painter(), next_rect, &next_resp);
        paint_icon(ui.painter(), next_rect.shrink(8.0), Icon::Next, TEXT_PRIMARY);
        if next_resp.clicked() {
            self.player.next_track();
        }

        let mut volume = self.player.config.volume;
        let pct_w = 40.0;
        let vol_w = 110.0;
        let vol_label_w = 28.0;
        let pct_x = bounds.right() - 6.0 - pct_w;
        let vol_rect =
            Rect::from_min_size(egui::pos2(pct_x - 10.0 - vol_w, cy - 8.0), Vec2::new(vol_w, 16.0));
        let vol_label_left = vol_rect.left() - 8.0 - vol_label_w;

        let vol_resp = ui.interact(vol_rect, ui.scope_id().with("tr-vol"), Sense::click_and_drag());
        let filled = if vol_resp.dragged() || vol_resp.clicked() {
            let x =
                vol_resp.interact_pointer_pos().map(|pointer| pointer.x).unwrap_or(vol_rect.left());
            ((x - vol_rect.left()) / vol_rect.width()).clamp(0.0, 1.0)
        } else {
            volume
        };
        paint_meter(ui.painter(), vol_rect, filled, accent, SLOT_BG);
        if (filled - volume).abs() > 0.001 && (vol_resp.dragged() || vol_resp.clicked()) {
            self.player.preview_volume(filled);
            volume = filled;
        }
        if vol_resp.drag_stopped() || (vol_resp.clicked() && !vol_resp.dragged()) {
            self.player.commit_volume();
        }

        let font = FontId::proportional(13.0);
        ui.painter().text(
            egui::pos2(vol_rect.left() - 8.0, cy),
            egui::Align2::RIGHT_CENTER,
            "Vol",
            font.clone(),
            TEXT_SECONDARY,
        );
        ui.painter().text(
            egui::pos2(pct_x, cy),
            egui::Align2::LEFT_CENTER,
            format!("{}%", (volume * 100.0).round() as i32),
            font.clone(),
            TEXT_PRIMARY,
        );

        let left_edge = next_rect.right() + 24.0;
        let right_edge = vol_label_left - 24.0;
        let group_avail = (right_edge - left_edge).max(160.0);
        let seek_w = (group_avail - 48.0 - 8.0 - 12.0 - 48.0).clamp(48.0, 620.0);
        let group_w = 48.0 + 8.0 + seek_w + 12.0 + 48.0;
        let gx = left_edge + (group_avail - group_w).max(0.0) * 0.5;
        let seek_rect =
            Rect::from_min_size(egui::pos2(gx + 56.0, cy - 8.0), Vec2::new(seek_w, 16.0));
        let frac = if dur > 0.0 {
            (pos / dur) as f32
        } else {
            0.0
        };
        let seek_resp =
            ui.interact(seek_rect, ui.scope_id().with("tr-seek"), Sense::click_and_drag());
        let shown = if seek_resp.dragged() || seek_resp.clicked() {
            let x = seek_resp
                .interact_pointer_pos()
                .map(|pointer| pointer.x)
                .unwrap_or(seek_rect.left());
            ((x - seek_rect.left()) / seek_rect.width()).clamp(0.0, 1.0)
        } else {
            frac.clamp(0.0, 1.0)
        };
        paint_meter(ui.painter(), seek_rect, shown, accent, SLOT_BG);
        if seek_resp.dragged() || seek_resp.clicked() {
            self.player.seek_frac(shown);
        }

        ui.painter().text(
            egui::pos2(seek_rect.left() - 8.0, cy),
            egui::Align2::RIGHT_CENTER,
            format!("-{}", clock(remain)),
            font.clone(),
            TEXT_SECONDARY,
        );
        ui.painter().text(
            egui::pos2(seek_rect.right() + 12.0, cy),
            egui::Align2::LEFT_CENTER,
            clock(dur),
            font,
            TEXT_PRIMARY,
        );
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui, _text: Color32) {
        const BTN_H: f32 = 28.0;
        const FOOTER_GAP: f32 = 8.0;
        const BOTTOM_INSET: f32 = 1.0;

        let bounds = ui.available_rect_before_wrap();
        ui.allocate_rect(bounds, Sense::hover());

        let bar_bottom = (bounds.bottom() - BOTTOM_INSET).max(bounds.top());
        let bar_top = (bar_bottom - BTN_H).max(bounds.top());
        let bar_rect = Rect::from_min_max(
            egui::pos2(bounds.left(), bar_top),
            egui::pos2(bounds.right(), bar_bottom),
        );
        let scroll_bottom = (bar_rect.top() - FOOTER_GAP).max(bounds.top());
        let scroll_rect = Rect::from_min_max(bounds.min, egui::pos2(bounds.right(), scroll_bottom));

        let mut scroll_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(scroll_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        scroll_ui.set_clip_rect(scroll_rect);
        inertial_scroll_show(&mut scroll_ui, "settings-scroll", [false, false], None, |ui| {
            ui.label(
                egui::RichText::new("Music folder. Playlists are m3u files in that folder.")
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 90.0).max(80.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.music_draft)
                        .desired_width(width)
                        .hint_text("Music folder"),
                );
                if ui.button("Browse").clicked() {
                    if let Some(path) =
                        rfd::FileDialog::new().set_title("Music folder").pick_folder()
                    {
                        self.music_draft = path.display().to_string();
                    }
                }
            });

            ui.add_space(12.0);

            let cur_size = self.player.config.thumb_size;
            let (new_size, normalize_size) = factorio_param_slider(
                ui,
                "thumb-size",
                "Размер миниатюры",
                cur_size,
                20.0..=96.0,
                &mut self.thumb_size_draft,
                "px",
                true,
            );
            if let Some(val) = new_size {
                self.player.set_thumb_size(val);
            }
            if normalize_size {
                self.thumb_size_draft = format!("{}", self.player.config.thumb_size.round() as i32);
            }

            ui.add_space(10.0);
            let cur_blur = self.player.config.thumb_blur;
            let (new_blur, normalize_blur) = factorio_param_slider(
                ui,
                "thumb-blur",
                "Размытие миниатюры",
                cur_blur,
                0.0..=8.0,
                &mut self.thumb_blur_draft,
                "px",
                false,
            );
            if let Some(val) = new_blur {
                self.player.set_thumb_blur(val);
            }
            if normalize_blur {
                self.thumb_blur_draft = format_blur(self.player.config.thumb_blur);
            }
            ui.add_space(4.0);
        });

        let btn_h = bar_rect.height().max(0.0);
        let del_rect = Rect::from_min_size(bar_rect.min, Vec2::new(92.0, btn_h));
        let del_resp = ui.interact(del_rect, ui.scope_id().with("settings-del-db"), Sense::click());
        let del_fill = if del_resp.hovered() {
            DANGER_HOVER
        } else {
            DANGER_BG
        };
        ui.painter().rect_filled(del_rect, CornerRadius::ZERO, del_fill);
        ui.painter().rect_stroke(
            del_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            del_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Delete DB",
            FontId::proportional(13.0),
            TEXT_PRIMARY,
        );

        let save_rect = Rect::from_min_size(
            egui::pos2(bar_rect.right() - 84.0, bar_rect.top()),
            Vec2::new(84.0, btn_h),
        );
        let save_resp = ui.interact(save_rect, ui.scope_id().with("settings-save"), Sense::click());
        let save_fill = if save_resp.hovered() {
            AMBER
        } else {
            ACCENT
        };
        ui.painter().rect_filled(save_rect, CornerRadius::ZERO, save_fill);
        ui.painter().rect_stroke(
            save_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            save_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Save",
            FontId::proportional(13.0),
            DARK_INK,
        );

        let cancel_rect = Rect::from_min_size(
            egui::pos2(save_rect.left() - 8.0 - 84.0, bar_rect.top()),
            Vec2::new(84.0, btn_h),
        );
        let cancel_resp =
            ui.interact(cancel_rect, ui.scope_id().with("settings-cancel"), Sense::click());
        paint_button_face(ui.painter(), cancel_rect, &cancel_resp);
        ui.painter().text(
            cancel_rect.center(),
            egui::Align2::CENTER_CENTER,
            "Cancel",
            FontId::proportional(13.0),
            TEXT_PRIMARY,
        );

        if del_resp.clicked() {
            self.cancel_settings();
            self.player.delete_database();
            self.folds_ready = false;
            self.followed_playlist = false;
        } else if save_resp.clicked() {
            self.save_settings();
        } else if cancel_resp.clicked() {
            self.cancel_settings();
        }
    }

    fn draw_settings_overlay(&mut self, ctx: &egui::Context, screen: Rect) {
        if !self.settings_open || self.layout_cache.settings_block.is_none() {
            return;
        }
        let panel_w = (screen.width() * 0.5).clamp(280.0, (screen.width() - 16.0).max(280.0));
        let panel_h = (screen.height() * 0.5).clamp(200.0, (screen.height() - 16.0).max(200.0));
        let panel_rect = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));

        egui::Area::new(egui::Id::unique("kaltvox-settings-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .constrain(false)
            .movable(false)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(120),
                );
                if resp.clicked() {
                    self.cancel_settings();
                }
            });

        egui::Area::new(egui::Id::unique("kaltvox-settings-panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(panel_rect.min)
            .constrain(false)
            .movable(false)
            .show(ctx, |ui| {
                ui.allocate_exact_size(panel_rect.size(), Sense::hover());
                self.draw_parsed_block(ui, 0, true, panel_rect, screen);
            });
    }

    fn paint_track_tabs(
        &mut self,
        ui: &mut egui::Ui,
        strip: Rect,
        tracks_top: f32,
        panel: Color32,
        edge: Color32,
        text: Color32,
        accent: Color32,
    ) {
        let playlist_name = self.player.library().and_then(|lib| {
            self.player
                .selected()
                .and_then(|index| lib.playlists.get(index).map(|list| list.name.clone()))
        });
        let mut labels = vec![
            (CenterTab::Library, "Library".to_string(), 112.0),
            (CenterTab::Playlists, "Playlists".to_string(), 120.0),
            (CenterTab::Signal, "Visualisator".to_string(), 140.0),
        ];
        if let Some(name) = playlist_name {
            let w = (name.chars().count() as f32 * 7.5 + 32.0).clamp(80.0, 200.0);
            labels.push((CenterTab::Chosen, name, w));
        }
        let painter = ui.painter();
        let gap = 6.0;
        let tab_h = 22.0;
        let border = 2.0;
        let mut x = strip.left();
        for (tab, label, width) in &labels {
            let selected = *tab == self.center;
            let bottom = if selected {
                (tracks_top + border).max(strip.top() + tab_h)
            } else {
                strip.top() + tab_h
            };
            let rect =
                Rect::from_min_max(egui::pos2(x, strip.top()), egui::pos2(x + *width, bottom));
            painter.rect_filled(
                rect,
                CornerRadius::ZERO,
                if selected {
                    panel
                } else {
                    DARK_BG
                },
            );
            // Top border
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(rect.width(), border)),
                CornerRadius::ZERO,
                edge,
            );
            // Left border
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(border, rect.height())),
                CornerRadius::ZERO,
                edge,
            );
            // Right border
            painter.rect_filled(
                Rect::from_min_size(
                    egui::pos2(rect.right() - border, rect.top()),
                    Vec2::new(border, rect.height()),
                ),
                CornerRadius::ZERO,
                edge,
            );
            if !selected {
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.left(), rect.bottom() - border),
                        Vec2::new(rect.width(), border),
                    ),
                    CornerRadius::ZERO,
                    edge,
                );
            }
            let text_center = egui::pos2(rect.center().x, strip.top() + tab_h * 0.5);
            painter.text(
                text_center,
                egui::Align2::CENTER_CENTER,
                label,
                FontId::proportional(13.0),
                if selected {
                    accent
                } else {
                    text
                },
            );
            let response = ui.interact(rect, ui.scope_id().with(("tab", label)), Sense::click());
            if response.clicked() {
                self.center = *tab;
            }
            x += *width + gap;
        }
    }

    fn follow_playlist(&mut self) {
        if self.followed_playlist {
            return;
        }
        if self.player.selected().is_some() {
            self.center = CenterTab::Chosen;
            self.followed_playlist = true;
        }
    }

    fn prepare_folds(&mut self) {
        if !self.player.library_ready() {
            if self.folds_ready {
                self.folds_ready = false;
                self.open_artists.clear();
                self.open_albums.clear();
            }
            return;
        }
        if self.folds_ready {
            return;
        }
        let Some(lib) = self.player.library() else {
            return;
        };
        if lib.tracks.is_empty() {
            return;
        }
        for track in &lib.tracks {
            self.open_artists.insert(track.artist.clone());
            self.open_albums.insert(album_key(&track.artist, &track.album));
        }
        self.folds_ready = true;
    }

    fn ensure_groups_cache(&mut self) {
        let gen = self.player.library_generation();
        if self.cached_groups_gen == gen {
            return;
        }
        self.cached_groups_gen = gen;
        self.cached_groups = self.player.library().map(group_library).unwrap_or_default();
    }

    fn open_context_menu(&mut self, ctx: &egui::Context, pos: egui::Pos2, kind: ContextMenuKind) {
        self.context_menu = Some(OpenContextMenu {
            pos,
            kind,
            opened_frame: ctx.cumulative_frame_nr(),
            playlist_submenu_open: false,
        });
    }

    fn draw_context_menu(&mut self, ctx: &egui::Context, screen: Rect) {
        let Some(menu_snapshot) = self
            .context_menu
            .as_ref()
            .map(|m| (m.pos, m.kind.clone(), m.opened_frame, m.playlist_submenu_open))
        else {
            return;
        };
        let (raw_pos, kind, opened_frame, mut submenu_open) = menu_snapshot;
        let menu_w = 216.0;
        let item_h = 28.0;
        let pad = 4.0;
        let header_h = match &kind {
            ContextMenuKind::LibraryTracks {
                header: Some(_),
                ..
            } => 24.0,
            ContextMenuKind::PlaylistTracks {
                rows,
                ..
            } if rows.len() > 1 => 24.0,
            _ => 0.0,
        };
        let item_count = match &kind {
            ContextMenuKind::LibraryTracks {
                single_library_track: true,
                tracks,
                ..
            } if tracks.len() == 1 => 3.0,
            ContextMenuKind::LibraryTracks {
                ..
            } => 2.0,
            ContextMenuKind::PlaylistTracks {
                rows,
                ..
            } if rows.len() == 1 => 4.0,
            ContextMenuKind::PlaylistTracks {
                ..
            } => 3.0,
            ContextMenuKind::PlaylistItem {
                ..
            } => 2.0,
        };
        let est_h = pad * 2.0 + header_h + item_count * item_h;
        let bounds = screen.shrink(8.0);
        let menu_pos = egui::pos2(
            raw_pos.x.clamp(bounds.left(), (bounds.right() - menu_w).max(bounds.left())),
            raw_pos.y.clamp(bounds.top(), (bounds.bottom() - est_h).max(bounds.top())),
        );

        let mut close_menu = false;
        let mut add_item_rect: Option<Rect> = None;
        let mut hover_other_item = false;
        let mut sub_track_indices: Vec<usize> = Vec::new();
        let mut new_modal: Option<ModalDialog> = None;

        let main_area = egui::Area::new(egui::Id::unique("kaltvox-ctx-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu_pos)
            .constrain(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(PANEL_BG)
                    .stroke(Stroke::new(2.0, BORDER))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(egui::Margin::same(pad as i8))
                    .show(ui, |ui| {
                        ui.set_width(menu_w - pad * 2.0);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        match &kind {
                            ContextMenuKind::LibraryTracks {
                                tracks,
                                play_start,
                                title,
                                header,
                                single_library_track,
                            } => {
                                if let Some(text) = header {
                                    ctx_header(ui, text);
                                }
                                let play_resp = ctx_menu_item(ui, "Воспроизвести", false);
                                if play_resp.clicked() {
                                    if *single_library_track && tracks.len() == 1 {
                                        self.play_library_track(*play_start);
                                    } else {
                                        self.player.play_indices(tracks, *play_start);
                                    }
                                    close_menu = true;
                                }
                                let add_resp = ctx_menu_item(ui, "Добавить в плейлист", false);
                                if add_resp.clicked() {
                                    new_modal = Some(ModalDialog::PickPlaylist {
                                        tracks: tracks.clone(),
                                        title: title.clone(),
                                    });
                                    close_menu = true;
                                }
                                if *single_library_track && tracks.len() == 1 {
                                    let edit_resp =
                                        ctx_menu_item(ui, "Редактировать метаданные", false);
                                    if edit_resp.clicked() {
                                        if let Some(editor) =
                                            self.load_metadata_editor(ctx, tracks[0])
                                        {
                                            new_modal =
                                                Some(ModalDialog::EditMetadata(Box::new(editor)));
                                        }
                                        close_menu = true;
                                    }
                                }
                            }
                            ContextMenuKind::PlaylistTracks {
                                rows,
                                clicked_row,
                            } => {
                                let sidebar = self.player.sidebar();
                                let track_indices: Vec<usize> =
                                    rows.iter().filter_map(|&r| sidebar.get(r).copied()).collect();
                                if rows.len() > 1 {
                                    ctx_header(ui, &format!("Выбрано треков: {}", rows.len()));
                                }
                                let play_resp = ctx_menu_item(ui, "Воспроизвести", false);
                                if play_resp.hovered() {
                                    hover_other_item = true;
                                }
                                if play_resp.clicked() {
                                    if rows.len() == 1 {
                                        self.player.play_row(*clicked_row);
                                    } else if let Some(&first) = track_indices.first() {
                                        self.player.play_indices(&track_indices, first);
                                    }
                                    close_menu = true;
                                }
                                let add_resp = ctx_menu_item(ui, "Добавить в плейлист", true);
                                add_item_rect = Some(add_resp.rect);
                                if add_resp.hovered() || add_resp.clicked() {
                                    submenu_open = true;
                                }
                                sub_track_indices = track_indices.clone();
                                if rows.len() == 1 {
                                    if let Some(&single_idx) = track_indices.first() {
                                        let edit_resp =
                                            ctx_menu_item(ui, "Редактировать метаданные", false);
                                        if edit_resp.hovered() {
                                            hover_other_item = true;
                                        }
                                        if edit_resp.clicked() {
                                            if let Some(editor) =
                                                self.load_metadata_editor(ctx, single_idx)
                                            {
                                                new_modal = Some(ModalDialog::EditMetadata(
                                                    Box::new(editor),
                                                ));
                                            }
                                            close_menu = true;
                                        }
                                    }
                                }
                                let del_resp = ctx_menu_item(ui, "Удалить из плейлиста", false);
                                if del_resp.hovered() {
                                    hover_other_item = true;
                                }
                                if del_resp.clicked() {
                                    self.player.remove_sidebar_rows(rows);
                                    self.chosen_selected.clear();
                                    self.chosen_anchor = None;
                                    close_menu = true;
                                }
                            }
                            ContextMenuKind::PlaylistItem {
                                playlist_index,
                                playlist_name,
                            } => {
                                let play_resp = ctx_menu_item(ui, "Воспроизвести", false);
                                if play_resp.clicked() {
                                    self.player.play_playlist(*playlist_index);
                                    self.center = CenterTab::Chosen;
                                    close_menu = true;
                                }
                                let del_resp = ctx_menu_item(ui, "Удалить", false);
                                if del_resp.clicked() {
                                    new_modal = Some(ModalDialog::ConfirmDeletePlaylist {
                                        playlist_index: *playlist_index,
                                        playlist_name: playlist_name.clone(),
                                    });
                                    close_menu = true;
                                }
                            }
                        }
                    });
            });

        let main_rect = main_area.response.rect;
        let mut sub_rect: Option<Rect> = None;

        if submenu_open {
            if let Some(anchor) = add_item_rect {
                let playlists: Vec<(usize, String, PlaylistMembership)> = self
                    .player
                    .library()
                    .map(|lib| {
                        lib.playlists
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                (
                                    i,
                                    p.name.clone(),
                                    self.player.playlist_membership(i, &sub_track_indices),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let sub_w = 220.0;
                let max_sub_h = (bounds.height()).min(340.0);
                let content_h = if playlists.is_empty() {
                    36.0
                } else {
                    (playlists.len() as f32 * 28.0 + pad * 2.0).min(max_sub_h)
                };
                let mut sx = main_rect.right() + 2.0;
                if sx + sub_w > bounds.right() {
                    sx = (main_rect.left() - sub_w - 2.0).max(bounds.left());
                }
                let sy = (anchor.top() - pad)
                    .clamp(bounds.top(), (bounds.bottom() - content_h).max(bounds.top()));
                let sub_area = egui::Area::new(egui::Id::unique("kaltvox-ctx-submenu"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(sx, sy))
                    .constrain(false)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(PANEL_BG)
                            .stroke(Stroke::new(2.0, BORDER))
                            .corner_radius(CornerRadius::ZERO)
                            .inner_margin(egui::Margin::same(pad as i8))
                            .show(ui, |ui| {
                                ui.set_width(sub_w - pad * 2.0);
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                if playlists.is_empty() {
                                    ctx_header(ui, "Нет плейлистов");
                                } else {
                                    let inner_max_h = (max_sub_h - pad * 2.0).max(28.0);
                                    ui.scope(|ui| {
                                        inertial_scroll_show(
                                            ui,
                                            "ctx-pl-submenu",
                                            [false, true],
                                            Some(inner_max_h),
                                            |ui| {
                                                for (pl_idx, pl_name, membership) in playlists {
                                                    if playlist_check_row(
                                                        ui, &pl_name, None, membership,
                                                    )
                                                    .clicked()
                                                    {
                                                        self.player.toggle_tracks_in_playlist(
                                                            pl_idx,
                                                            &sub_track_indices,
                                                        );
                                                    }
                                                }
                                            },
                                        );
                                    });
                                }
                            });
                    });
                sub_rect = Some(sub_area.response.rect);
            }
        }

        if hover_other_item {
            let pointer_in_sub = ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| sub_rect.is_some_and(|r| r.contains(p)));
            if !pointer_in_sub {
                submenu_open = false;
            }
        }

        let clicked_outside = ctx.cumulative_frame_nr() > opened_frame
            && ctx.input(|i| {
                (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
                    && i.pointer.interact_pos().is_some_and(|p| {
                        !main_rect.contains(p) && !sub_rect.is_some_and(|r| r.contains(p))
                    })
            });

        if close_menu || clicked_outside {
            self.context_menu = None;
        } else if let Some(menu) = self.context_menu.as_mut() {
            menu.playlist_submenu_open = submenu_open;
        }
        if let Some(modal) = new_modal {
            self.modal = Some(modal);
        }
    }

    fn draw_modal(&mut self, ctx: &egui::Context, screen: Rect) {
        if self.modal.is_none() {
            return;
        }
        let mut close_modal = false;
        egui::Area::new(egui::Id::unique("kaltvox-modal-layer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                let painter = ui.painter();
                painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(140));

                let dialog_size = match self.modal.as_ref().unwrap() {
                    ModalDialog::PickPlaylist {
                        title,
                        ..
                    } => {
                        let dialog_w = 360.0_f32.min((screen.width() - 32.0).max(240.0));
                        let text_w = (dialog_w - 28.0).max(120.0);
                        let title_h = painter
                            .layout(title.clone(), FontId::proportional(12.0), TEXT_MUTED, text_w)
                            .size()
                            .y;
                        let count = self.player.library().map(|l| l.playlists.len()).unwrap_or(0);
                        let list_h = (count.max(1) as f32 * 30.0).clamp(64.0, 260.0);
                        let raw_h = 4.0 + 26.0 + 10.0 + title_h + 6.0 + list_h + 6.0 + 34.0 + 12.0;
                        let max_h = (screen.height() - 40.0).max(180.0);
                        Vec2::new(dialog_w, raw_h.clamp(180.0, 440.0_f32.min(max_h)))
                    }
                    ModalDialog::ConfirmDeletePlaylist {
                        playlist_name,
                        ..
                    } => {
                        let dialog_w = 380.0_f32.min((screen.width() - 32.0).max(240.0));
                        let text_w = (dialog_w - 28.0).max(120.0);
                        let msg = format!("Удалить плейлист «{playlist_name}»?");
                        let msg_h = painter
                            .layout(msg, FontId::proportional(14.0), TEXT_PRIMARY, text_w)
                            .size()
                            .y;
                        let sub_h = painter
                            .layout(
                                "Файл .m3u будет удалён с диска.".to_string(),
                                FontId::proportional(12.0),
                                TEXT_MUTED,
                                text_w,
                            )
                            .size()
                            .y;
                        let raw_h = 4.0 + 26.0 + 12.0 + msg_h + 6.0 + sub_h + 18.0 + 28.0 + 14.0;
                        let max_h = (screen.height() - 40.0).max(156.0);
                        Vec2::new(dialog_w, raw_h.clamp(156.0, max_h))
                    }
                    ModalDialog::EditMetadata(_) => {
                        let dialog_w = 760.0_f32.min((screen.width() - 40.0).max(460.0));
                        let dialog_h = 540.0_f32.min((screen.height() - 40.0).max(340.0));
                        Vec2::new(dialog_w, dialog_h)
                    }
                };
                let dialog_rect = Rect::from_center_size(screen.center(), dialog_size);

                // Consume clicks on the 4 outer scrim bands so they don't leak below.
                let scrim_rects = [
                    Rect::from_min_max(screen.min, egui::pos2(screen.right(), dialog_rect.top())),
                    Rect::from_min_max(egui::pos2(screen.left(), dialog_rect.bottom()), screen.max),
                    Rect::from_min_max(
                        egui::pos2(screen.left(), dialog_rect.top()),
                        egui::pos2(dialog_rect.left(), dialog_rect.bottom()),
                    ),
                    Rect::from_min_max(
                        egui::pos2(dialog_rect.right(), dialog_rect.top()),
                        egui::pos2(screen.right(), dialog_rect.bottom()),
                    ),
                ];
                for (i, sr) in scrim_rects.iter().enumerate() {
                    if sr.width() > 0.0 && sr.height() > 0.0 {
                        let r = ui.interact(*sr, ui.scope_id().with(("scrim", i)), Sense::click());
                        if r.clicked() {
                            close_modal = true;
                        }
                    }
                }

                // Dialog shell + header
                paint_plate(ui.painter(), dialog_rect, PANEL_BG, BORDER, 2.0, 1.0);
                let inner = dialog_rect.shrink(2.0);
                let header_h = 26.0;
                let header = Rect::from_min_size(inner.min, Vec2::new(inner.width(), header_h));
                ui.painter().rect_filled(header, CornerRadius::ZERO, HEADER_BG);
                ui.painter().line_segment(
                    [header.left_bottom(), header.right_bottom()],
                    Stroke::new(1.0, BORDER),
                );
                let header_title = match self.modal.as_ref().unwrap() {
                    ModalDialog::PickPlaylist {
                        ..
                    } => "ДОБАВИТЬ В ПЛЕЙЛИСТ",
                    ModalDialog::ConfirmDeletePlaylist {
                        ..
                    } => "УДАЛИТЬ ПЛЕЙЛИСТ",
                    ModalDialog::EditMetadata(_) => "РЕДАКТИРОВАТЬ МЕТАДАННЫЕ",
                };
                ui.painter().text(
                    header.left_center() + Vec2::new(10.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    header_title,
                    FontId::proportional(13.0),
                    AMBER,
                );
                let close_rect = Rect::from_min_size(
                    egui::pos2(header.right() - header_h, header.top()),
                    Vec2::splat(header_h),
                );
                let close_resp =
                    ui.interact(close_rect, ui.scope_id().with("modal-close"), Sense::click());
                paint_icon(ui.painter(), close_rect.shrink(7.0), Icon::Close, AMBER);
                if close_resp.clicked() {
                    close_modal = true;
                }

                let content = Rect::from_min_max(
                    egui::pos2(inner.left() + 12.0, header.bottom() + 10.0),
                    egui::pos2(inner.right() - 12.0, inner.bottom() - 12.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                child.set_clip_rect(content);

                match self.modal.take() {
                    Some(ModalDialog::PickPlaylist {
                        tracks,
                        title,
                    }) => {
                        child.label(egui::RichText::new(&title).size(12.0).color(TEXT_MUTED));
                        child.add_space(6.0);
                        let footer_h = 34.0;
                        let list_h = (child.available_height() - footer_h).max(48.0);
                        let playlists: Vec<(usize, String, usize, PlaylistMembership)> = self
                            .player
                            .library()
                            .map(|lib| {
                                lib.playlists
                                    .iter()
                                    .enumerate()
                                    .map(|(i, p)| {
                                        (
                                            i,
                                            p.name.clone(),
                                            p.entries.len(),
                                            self.player.playlist_membership(i, &tracks),
                                        )
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        child.allocate_ui(Vec2::new(child.available_width(), list_h), |ui| {
                            if playlists.is_empty() {
                                ui.label(egui::RichText::new("Нет плейлистов").color(TEXT_MUTED));
                            } else {
                                inertial_scroll_show(
                                    ui,
                                    "modal-pick-playlist",
                                    [false, false],
                                    None,
                                    |ui| {
                                        for (pl_idx, pl_name, count, membership) in playlists {
                                            if playlist_check_row(
                                                ui,
                                                &pl_name,
                                                Some(count),
                                                membership,
                                            )
                                            .clicked()
                                            {
                                                self.player
                                                    .toggle_tracks_in_playlist(pl_idx, &tracks);
                                            }
                                        }
                                    },
                                );
                            }
                        });
                        child.add_space(6.0);
                        child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(84.0, 26.0), Sense::click());
                            paint_button_face(ui.painter(), rect, &resp);
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "Готово",
                                FontId::proportional(13.0),
                                TEXT_PRIMARY,
                            );
                            if resp.clicked() {
                                close_modal = true;
                            }
                        });
                        if !close_modal {
                            self.modal = Some(ModalDialog::PickPlaylist {
                                tracks,
                                title,
                            });
                        }
                    }
                    Some(ModalDialog::ConfirmDeletePlaylist {
                        playlist_index,
                        playlist_name,
                    }) => {
                        child.label(
                            egui::RichText::new(format!("Удалить плейлист «{playlist_name}»?"))
                                .size(14.0)
                                .color(TEXT_PRIMARY),
                        );
                        child.add_space(4.0);
                        child.label(
                            egui::RichText::new("Файл .m3u будет удалён с диска.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        child.add_space((child.available_height() - 28.0).max(8.0));
                        child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (del_rect, del_resp) =
                                ui.allocate_exact_size(Vec2::new(92.0, 26.0), Sense::click());
                            let fill = if del_resp.hovered() {
                                DANGER_HOVER
                            } else {
                                DANGER_BG
                            };
                            ui.painter().rect_filled(del_rect, CornerRadius::ZERO, fill);
                            ui.painter().rect_stroke(
                                del_rect,
                                CornerRadius::ZERO,
                                Stroke::new(1.0, BORDER),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                del_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "Удалить",
                                FontId::proportional(13.0),
                                TEXT_PRIMARY,
                            );
                            let (cancel_rect, cancel_resp) =
                                ui.allocate_exact_size(Vec2::new(88.0, 26.0), Sense::click());
                            paint_button_face(ui.painter(), cancel_rect, &cancel_resp);
                            ui.painter().text(
                                cancel_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                "Отмена",
                                FontId::proportional(13.0),
                                TEXT_PRIMARY,
                            );
                            if del_resp.clicked() {
                                self.player.delete_playlist(playlist_index);
                                self.chosen_selected.clear();
                                self.chosen_anchor = None;
                                if self.center == CenterTab::Chosen
                                    && self.player.selected().is_none()
                                {
                                    self.center = CenterTab::Playlists;
                                }
                                close_modal = true;
                            } else if cancel_resp.clicked() {
                                close_modal = true;
                            }
                        });
                        if !close_modal {
                            self.modal = Some(ModalDialog::ConfirmDeletePlaylist {
                                playlist_index,
                                playlist_name,
                            });
                        }
                    }
                    Some(ModalDialog::EditMetadata(mut editor)) => {
                        const BTN_H: f32 = 28.0;
                        const FOOTER_GAP: f32 = 8.0;
                        const BOTTOM_INSET: f32 = 1.0;

                        let bounds = child.available_rect_before_wrap();
                        child.allocate_rect(bounds, Sense::hover());

                        let bar_bottom = (bounds.bottom() - BOTTOM_INSET).max(bounds.top());
                        let bar_top = (bar_bottom - BTN_H).max(bounds.top());
                        let bar_rect = Rect::from_min_max(
                            egui::pos2(bounds.left(), bar_top),
                            egui::pos2(bounds.right(), bar_bottom),
                        );

                        let err_h = if editor.error.is_some() {
                            22.0
                        } else {
                            0.0
                        };
                        let body_bottom = (bar_rect.top() - FOOTER_GAP - err_h).max(bounds.top());
                        let body_rect =
                            Rect::from_min_max(bounds.min, egui::pos2(bounds.right(), body_bottom));

                        let left_w = 216.0_f32.min((body_rect.width() * 0.34).max(160.0));
                        let col_gap = 16.0;
                        let left_rect = Rect::from_min_max(
                            body_rect.min,
                            egui::pos2(body_rect.left() + left_w, body_rect.bottom()),
                        );
                        let right_rect = Rect::from_min_max(
                            egui::pos2(
                                (left_rect.right() + col_gap).min(body_rect.right()),
                                body_rect.top(),
                            ),
                            body_rect.max,
                        );

                        // Left column: cover preview + cover actions + file properties
                        let mut left_ui = child.new_child(
                            egui::UiBuilder::new()
                                .max_rect(left_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        left_ui.set_clip_rect(left_rect);
                        let side = (left_rect.width() - 8.0).clamp(100.0, 196.0);
                        let (art, _) =
                            left_ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                        left_ui.painter().rect_filled(art, CornerRadius::ZERO, SLOT_BG);
                        left_ui.painter().rect_stroke(
                            art,
                            CornerRadius::ZERO,
                            Stroke::new(1.0, BORDER),
                            egui::StrokeKind::Inside,
                        );
                        if let Some(tex) = &editor.cover_preview {
                            paint_image_cover(left_ui.painter(), art.shrink(1.0), tex);
                        } else {
                            left_ui.painter().text(
                                art.center(),
                                egui::Align2::CENTER_CENTER,
                                "Нет обложки",
                                FontId::proportional(12.0),
                                TEXT_MUTED,
                            );
                        }
                        left_ui.add_space(8.0);
                        if left_ui
                            .add_sized(Vec2::new(side, 26.0), egui::Button::new("Сменить обложку"))
                            .clicked()
                        {
                            if let Some(file) = rfd::FileDialog::new()
                                .set_title("Выбрать обложку")
                                .add_filter(
                                    "Images",
                                    &["jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "webp"],
                                )
                                .pick_file()
                            {
                                match std::fs::read(&file) {
                                    Ok(bytes) => {
                                        if let Some(tex) = decode_cover(ctx, &bytes) {
                                            editor.cover_preview = Some(tex);
                                            editor.cover_edit =
                                                crate::library::CoverEdit::Replace(bytes);
                                            editor.error = None;
                                        } else {
                                            editor.error = Some(
                                                "Не удалось прочитать изображение.".to_string(),
                                            );
                                        }
                                    }
                                    Err(err) => {
                                        editor.error =
                                            Some(format!("Не удалось открыть файл: {err}"));
                                    }
                                }
                            }
                        }
                        left_ui.add_space(4.0);
                        if left_ui
                            .add_sized(Vec2::new(side, 26.0), egui::Button::new("Удалить обложку"))
                            .clicked()
                        {
                            editor.cover_preview = None;
                            editor.cover_edit = crate::library::CoverEdit::Remove;
                            editor.error = None;
                        }
                        left_ui.add_space(10.0);
                        let file_name = editor
                            .path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("—")
                            .to_string();
                        left_ui
                            .label(egui::RichText::new(file_name).size(12.0).color(TEXT_PRIMARY))
                            .on_hover_text(editor.path.display().to_string());
                        let mut info_lines = vec![
                            format!("Формат: {}", editor.format_label),
                            format!("Длительность: {}", clock(editor.duration.as_secs_f64())),
                            format!("Размер: {}", format_bytes(editor.file_size)),
                        ];
                        if let Some(br) = editor.bitrate {
                            info_lines.push(format!("Битрейт: {br} kbps"));
                        }
                        if let Some(sr) = editor.sample_rate {
                            info_lines.push(format!("Частота: {sr} Hz"));
                        }
                        if let Some(ch) = editor.channels {
                            let label = match ch {
                                1 => "Mono".to_string(),
                                2 => "Stereo".to_string(),
                                n => format!("{n} ch"),
                            };
                            info_lines.push(format!("Каналы: {label}"));
                        }
                        for info in info_lines {
                            left_ui.label(egui::RichText::new(info).size(11.0).color(TEXT_MUTED));
                        }

                        // Right column: EasyTAG-style metadata fields
                        let mut right_ui = child.new_child(
                            egui::UiBuilder::new()
                                .max_rect(right_rect)
                                .layout(egui::Layout::top_down(egui::Align::Min)),
                        );
                        right_ui.set_clip_rect(right_rect);
                        inertial_scroll_show(
                            &mut right_ui,
                            "modal-edit-metadata",
                            [false, false],
                            None,
                            |ui| {
                                let field_w = (ui.available_width() - 10.0).max(160.0);
                                tag_field(ui, "Название", &mut editor.meta.title, field_w);
                                tag_field(ui, "Исполнитель", &mut editor.meta.artist, field_w);
                                tag_field(
                                    ui,
                                    "Исполнитель альбома",
                                    &mut editor.meta.album_artist,
                                    field_w,
                                );
                                tag_field(ui, "Альбом", &mut editor.meta.album, field_w);

                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("Год").size(12.0).color(TEXT_MUTED),
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(&mut editor.meta.year)
                                                .desired_width(64.0),
                                        );
                                    });
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("Трек")
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut editor.meta.track_number,
                                                )
                                                .desired_width(40.0),
                                            );
                                            ui.label(
                                                egui::RichText::new("/")
                                                    .size(12.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut editor.meta.track_total,
                                                )
                                                .desired_width(40.0),
                                            );
                                        });
                                    });
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new("Диск")
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut editor.meta.disc_number,
                                                )
                                                .desired_width(40.0),
                                            );
                                            ui.label(
                                                egui::RichText::new("/")
                                                    .size(12.0)
                                                    .color(TEXT_MUTED),
                                            );
                                            ui.add(
                                                egui::TextEdit::singleline(
                                                    &mut editor.meta.disc_total,
                                                )
                                                .desired_width(40.0),
                                            );
                                        });
                                    });
                                });
                                ui.add_space(4.0);

                                tag_field(ui, "Жанр", &mut editor.meta.genre, field_w);
                                tag_field(ui, "Композитор", &mut editor.meta.composer, field_w);
                                tag_field(
                                    ui,
                                    "Оригинальный исполнитель",
                                    &mut editor.meta.original_artist,
                                    field_w,
                                );
                                tag_field(
                                    ui,
                                    "Авторские права",
                                    &mut editor.meta.copyright,
                                    field_w,
                                );
                                ui.label(
                                    egui::RichText::new("Комментарий").size(12.0).color(TEXT_MUTED),
                                );
                                ui.add(
                                    egui::TextEdit::multiline(&mut editor.meta.comment)
                                        .desired_width(field_w)
                                        .desired_rows(3),
                                );
                                ui.add_space(6.0);
                            },
                        );

                        if let Some(err) = &editor.error {
                            child.painter().text(
                                egui::pos2(bounds.left(), bar_rect.top() - 12.0),
                                egui::Align2::LEFT_CENTER,
                                err,
                                FontId::proportional(12.0),
                                DANGER_HOVER,
                            );
                        }

                        // Footer action bar (explicit rect so buttons never clip)
                        let btn_h = bar_rect.height().max(0.0);
                        let reset_rect = Rect::from_min_size(bar_rect.min, Vec2::new(92.0, btn_h));
                        let reset_resp = child.interact(
                            reset_rect,
                            child.scope_id().with("meta-reset"),
                            Sense::click(),
                        );
                        paint_button_face(child.painter(), reset_rect, &reset_resp);
                        child.painter().text(
                            reset_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Сбросить",
                            FontId::proportional(13.0),
                            TEXT_PRIMARY,
                        );

                        let save_rect = Rect::from_min_size(
                            egui::pos2(bar_rect.right() - 98.0, bar_rect.top()),
                            Vec2::new(98.0, btn_h),
                        );
                        let save_resp = child.interact(
                            save_rect,
                            child.scope_id().with("meta-save"),
                            Sense::click(),
                        );
                        let save_fill = if save_resp.hovered() {
                            AMBER
                        } else {
                            ACCENT
                        };
                        child.painter().rect_filled(save_rect, CornerRadius::ZERO, save_fill);
                        child.painter().rect_stroke(
                            save_rect,
                            CornerRadius::ZERO,
                            Stroke::new(1.0, BORDER),
                            egui::StrokeKind::Inside,
                        );
                        child.painter().text(
                            save_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Сохранить",
                            FontId::proportional(13.0),
                            DARK_INK,
                        );

                        let cancel_rect = Rect::from_min_size(
                            egui::pos2(save_rect.left() - 8.0 - 88.0, bar_rect.top()),
                            Vec2::new(88.0, btn_h),
                        );
                        let cancel_resp = child.interact(
                            cancel_rect,
                            child.scope_id().with("meta-cancel"),
                            Sense::click(),
                        );
                        paint_button_face(child.painter(), cancel_rect, &cancel_resp);
                        child.painter().text(
                            cancel_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "Отмена",
                            FontId::proportional(13.0),
                            TEXT_PRIMARY,
                        );

                        if reset_resp.clicked() {
                            if let Some(reloaded) =
                                self.load_metadata_editor(ctx, editor.track_index)
                            {
                                *editor = reloaded;
                            } else {
                                editor.error =
                                    Some("Не удалось перечитать метаданные с диска.".to_string());
                            }
                        } else if save_resp.clicked() {
                            match self.player.save_track_metadata(
                                editor.track_index,
                                &editor.meta,
                                &editor.cover_edit,
                            ) {
                                Ok(()) => {
                                    if let Some(track) = self
                                        .player
                                        .library()
                                        .and_then(|lib| lib.tracks.get(editor.track_index))
                                    {
                                        self.open_artists.insert(track.artist.clone());
                                        self.open_albums
                                            .insert(album_key(&track.artist, &track.album));
                                    }
                                    close_modal = true;
                                }
                                Err(err) => {
                                    editor.error = Some(err);
                                }
                            }
                        } else if cancel_resp.clicked() {
                            close_modal = true;
                        }

                        if !close_modal {
                            self.modal = Some(ModalDialog::EditMetadata(editor));
                        }
                    }
                    None => {}
                }
            });
        if close_modal {
            self.modal = None;
        }
    }

    fn load_metadata_editor(
        &self,
        ctx: &egui::Context,
        track_index: usize,
    ) -> Option<MetadataEditorState> {
        let path = self.player.library()?.tracks.get(track_index)?.path.clone();
        let loaded = match crate::library::read_track_metadata(&path) {
            Ok(loaded) => loaded,
            Err(err) => {
                return Some(MetadataEditorState {
                    track_index,
                    path,
                    meta: crate::library::TrackMetadata::default(),
                    cover_edit: crate::library::CoverEdit::Keep,
                    cover_preview: None,
                    format_label: "—".to_string(),
                    duration: Duration::ZERO,
                    bitrate: None,
                    sample_rate: None,
                    channels: None,
                    file_size: 0,
                    error: Some(err),
                });
            }
        };
        let cover_preview = loaded.embedded_cover.as_deref().and_then(|b| decode_cover(ctx, b));
        Some(MetadataEditorState {
            track_index,
            path,
            meta: loaded.meta,
            cover_edit: crate::library::CoverEdit::Keep,
            cover_preview,
            format_label: loaded.format_label,
            duration: loaded.duration,
            bitrate: loaded.bitrate,
            sample_rate: loaded.sample_rate,
            channels: loaded.channels,
            file_size: loaded.file_size,
            error: None,
        })
    }

    fn track_line(&self, index: usize, playing: Option<usize>) -> Option<TrackLine> {
        let track = self.player.library()?.tracks.get(index)?;
        Some(TrackLine {
            title: track.display_title().to_string(),
            artist: author_line(&track.artist),
            time: clock(track.duration.as_secs_f64()),
            path: track.path.to_string_lossy().into_owned(),
            playing: playing == Some(index),
            selected: self.lib_selected.contains(&index),
        })
    }

    fn play_library_track(&mut self, index: usize) {
        let Some(lib) = self.player.library() else {
            return;
        };
        let Some(track) = lib.tracks.get(index) else {
            return;
        };
        let key = album_key(&track.artist, &track.album);
        let indices: Vec<usize> = lib
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, item)| album_key(&item.artist, &item.album) == key)
            .map(|(index, _)| index)
            .collect();
        self.player.play_indices(&indices, index);
    }

    fn cover_for_path(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.cover_hashes.get(path) {
            let hash = (*cached)?;
            if let Some(tex) = self.full_textures.get(&hash) {
                return Some(tex.clone());
            }
            let file = std::path::Path::new(path);
            let bytes = match self.player.thumbnail(file) {
                CachedThumb::Ready(_, bytes) => bytes,
                CachedThumb::Pending => {
                    self.player.request_thumb(file);
                    return None;
                }
                CachedThumb::Missing => return None,
            };
            let Some(tex) = decode_cover(ctx, &bytes) else {
                self.cover_hashes.insert(path.to_string(), None);
                return None;
            };
            self.full_textures.insert(hash, tex.clone());
            return Some(tex);
        }
        let file = std::path::Path::new(path);
        let (hash, bytes) = match self.player.thumbnail(file) {
            CachedThumb::Ready(h, bytes) => (h, bytes),
            CachedThumb::Missing => {
                self.cover_hashes.insert(path.to_string(), None);
                return None;
            }
            CachedThumb::Pending => {
                self.player.request_thumb(file);
                return None;
            }
        };
        if let Some(texture) = self.full_textures.get(&hash) {
            self.cover_hashes.insert(path.to_string(), Some(hash));
            return Some(texture.clone());
        }
        let Some(texture) = decode_cover(ctx, &bytes) else {
            self.cover_hashes.insert(path.to_string(), None);
            return None;
        };
        self.full_textures.insert(hash, texture.clone());
        self.cover_hashes.insert(path.to_string(), Some(hash));
        Some(texture)
    }

    fn ensure_row_tex_key(&mut self, ctx: &egui::Context) -> (u32, f32) {
        let ppp = ctx.pixels_per_point().clamp(1.0, 4.0);
        let target_px = (self.player.config.thumb_size * ppp).round().clamp(16.0, 256.0) as u32;
        let blur_key = (self.player.config.thumb_blur * 100.0).round() as u32;
        if self.row_tex_key != (target_px, blur_key) {
            self.row_textures.clear();
            self.row_decode_inflight.clear();
            self.row_decode_failed.clear();
            self.row_decode_worker.bump_gen();
            self.row_tex_key = (target_px, blur_key);
        }
        (target_px, self.player.config.thumb_blur * ppp)
    }

    fn row_cover_for_path(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        self.request_row_cover(ctx, path, true)
    }

    fn prefetch_row_covers_batch(&mut self, ctx: &egui::Context, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let path_refs: Vec<&std::path::Path> =
            paths.iter().map(|s| std::path::Path::new(s.as_str())).collect();
        self.player.prefetch_thumbnails(&path_refs);
        for path in paths {
            let _ = self.request_row_cover(ctx, path, false);
        }
    }

    fn request_row_cover(
        &mut self,
        ctx: &egui::Context,
        path: &str,
        visible: bool,
    ) -> Option<egui::TextureHandle> {
        let (target_px, sigma_px) = self.ensure_row_tex_key(ctx);
        if let Some(cached) = self.cover_hashes.get(path).copied() {
            let Some(hash) = cached else {
                return None;
            };
            if let Some(tex) = self.row_textures.get(&hash) {
                return Some(tex.clone());
            }
            if self.row_decode_failed.contains(&hash) {
                return None;
            }
            if self.row_decode_inflight.contains(&hash) {
                if visible {
                    self.row_decode_worker.promote(hash);
                }
                return None;
            }
        }
        let file = std::path::Path::new(path);
        let (hash, bytes) = match self.player.thumbnail(file) {
            CachedThumb::Ready(hash, bytes) => {
                self.cover_hashes.insert(path.to_string(), Some(hash));
                if let Some(tex) = self.row_textures.get(&hash) {
                    return Some(tex.clone());
                }
                if self.row_decode_failed.contains(&hash) {
                    return None;
                }
                if self.row_decode_inflight.contains(&hash) {
                    if visible {
                        self.row_decode_worker.promote(hash);
                    }
                    return None;
                }
                (hash, bytes)
            }
            CachedThumb::Missing => {
                self.cover_hashes.insert(path.to_string(), None);
                return None;
            }
            CachedThumb::Pending => {
                if visible {
                    self.player.request_thumb(file);
                }
                return None;
            }
        };
        let gen = self.row_decode_worker.current_gen();
        if self.row_decode_worker.enqueue(
            RowDecodeJob {
                hash,
                gen,
                target_px,
                sigma_px,
                bytes,
            },
            visible,
        ) {
            self.row_decode_inflight.insert(hash);
        }
        None
    }
}

struct TrackLine {
    title: String,
    artist: String,
    time: String,
    path: String,
    playing: bool,
    selected: bool,
}

struct AlbumGroup {
    key: String,
    label: String,
    tracks: Vec<usize>,
}

struct ArtistGroup {
    artist: String,
    label: String,
    albums: Vec<AlbumGroup>,
}

fn group_library(lib: &Library) -> Vec<ArtistGroup> {
    let mut artists: Vec<ArtistGroup> = Vec::new();
    let mut artist_idx: HashMap<&str, usize> = HashMap::new();
    let mut album_idx: HashMap<(&str, &str), usize> = HashMap::new();
    for (index, track) in lib.tracks.iter().enumerate() {
        let a_pos = match artist_idx.get(track.artist.as_str()).copied() {
            Some(pos) => pos,
            None => {
                let pos = artists.len();
                artists.push(ArtistGroup {
                    label: author_line(&track.artist),
                    artist: track.artist.clone(),
                    albums: Vec::new(),
                });
                artist_idx.insert(track.artist.as_str(), pos);
                pos
            }
        };
        let pair = (track.artist.as_str(), track.album.as_str());
        if let Some(&al_pos) = album_idx.get(&pair) {
            artists[a_pos].albums[al_pos].tracks.push(index);
        } else {
            let al_pos = artists[a_pos].albums.len();
            artists[a_pos].albums.push(AlbumGroup {
                key: album_key(&track.artist, &track.album),
                label: if track.album.is_empty() {
                    "Без альбома".into()
                } else {
                    track.album.clone()
                },
                tracks: vec![index],
            });
            album_idx.insert(pair, al_pos);
        }
    }
    artists.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    for artist in &mut artists {
        artist.albums.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    }
    artists
}

fn album_key(artist: &str, album: &str) -> String {
    format!("{artist}\0{album}")
}

fn author_line(artist: &str) -> String {
    if artist.trim().is_empty() {
        "Автора трека".into()
    } else {
        artist.to_string()
    }
}

fn ru_span(seconds: u64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let minutes = minutes % 60;
    if hours == 0 {
        format!("{minutes} минуты")
    } else {
        format!("{hours} час {minutes} минуты")
    }
}

fn disclosure(
    ui: &mut egui::Ui,
    label: &str,
    open: bool,
    color: Color32,
    artist: bool,
) -> egui::Response {
    let height = if artist {
        26.0
    } else {
        22.0
    };
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let arrow = Rect::from_min_size(
            rect.min
                + Vec2::new(
                    if artist {
                        2.0
                    } else {
                        18.0
                    },
                    (height - 10.0) * 0.5,
                ),
            Vec2::splat(10.0),
        );
        paint_icon(
            painter,
            arrow,
            if open {
                Icon::Down
            } else {
                Icon::Right
            },
            color,
        );
        painter.text(
            rect.left_center()
                + Vec2::new(
                    if artist {
                        18.0
                    } else {
                        34.0
                    },
                    0.0,
                ),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::proportional(if artist {
                15.0
            } else {
                13.0
            }),
            color,
        );
    }
    response
}

#[allow(dead_code)]
fn covered_row(
    ui: &mut egui::Ui,
    line: &TrackLine,
    cover: Option<&egui::TextureHandle>,
    show_author: bool,
    thumb_size: f32,
    text: Color32,
    accent: Color32,
    muted: Color32,
) -> egui::Response {
    let min_h = if show_author {
        40.0
    } else {
        28.0
    };
    let height = (thumb_size + 8.0).max(min_h);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    paint_covered_row(
        ui,
        rect,
        &response,
        line,
        cover,
        show_author,
        thumb_size,
        text,
        accent,
        muted,
    );
    response
}

fn covered_row_draggable(
    ui: &mut egui::Ui,
    line: &TrackLine,
    cover: Option<&egui::TextureHandle>,
    show_author: bool,
    thumb_size: f32,
    text: Color32,
    accent: Color32,
    muted: Color32,
) -> egui::Response {
    let min_h = if show_author {
        40.0
    } else {
        28.0
    };
    let height = (thumb_size + 8.0).max(min_h);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click_and_drag());
    paint_covered_row(
        ui,
        rect,
        &response,
        line,
        cover,
        show_author,
        thumb_size,
        text,
        accent,
        muted,
    );
    response
}

fn tag_field(ui: &mut egui::Ui, label: &str, value: &mut String, width: f32) {
    ui.label(egui::RichText::new(label).size(12.0).color(TEXT_MUTED));
    ui.add(egui::TextEdit::singleline(value).desired_width(width));
    ui.add_space(4.0);
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} МБ", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} КБ", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} Б")
    }
}

fn paint_covered_row(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    line: &TrackLine,
    cover: Option<&egui::TextureHandle>,
    show_author: bool,
    thumb_size: f32,
    text: Color32,
    accent: Color32,
    muted: Color32,
) {
    let height = rect.height();
    if line.playing {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, ROW_ACTIVE);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            CornerRadius::ZERO,
            accent,
        );
        if line.selected {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xff, 0xb1, 0x43, 120)),
                egui::StrokeKind::Inside,
            );
        }
    } else if line.selected {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, ROW_SELECTED);
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height())),
            CornerRadius::ZERO,
            AMBER,
        );
        ui.painter().rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(0xff, 0xb1, 0x43, 90)),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, Color32::from_white_alpha(12));
    }
    let art_side = thumb_size.min(height - 6.0).max(16.0);
    let art = Rect::from_min_size(
        rect.min + Vec2::new(8.0, (height - art_side) * 0.5),
        Vec2::splat(art_side),
    );
    ui.painter().rect_filled(art, CornerRadius::ZERO, SLOT_BG);
    if let Some(cover) = cover {
        paint_image_cover(ui.painter(), art, cover);
    }
    let text_x = art.right()
        + if show_author {
            12.0
        } else {
            10.0
        };
    if show_author {
        let block_top = rect.center().y - 18.0;
        ui.painter().text(
            egui::pos2(text_x, block_top),
            egui::Align2::LEFT_TOP,
            &line.title,
            FontId::proportional(14.0),
            if line.playing {
                AMBER
            } else {
                text
            },
        );
        ui.painter().text(
            egui::pos2(text_x, block_top + 19.0),
            egui::Align2::LEFT_TOP,
            &line.artist,
            FontId::proportional(12.0),
            muted,
        );
    } else {
        ui.painter().text(
            egui::pos2(text_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &line.title,
            FontId::proportional(14.0),
            if line.playing {
                AMBER
            } else {
                text
            },
        );
    }
    ui.painter().text(
        rect.right_center() + Vec2::new(-12.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        &line.time,
        FontId::proportional(13.0),
        TEXT_SECONDARY,
    );
}

fn list_row(
    ui: &mut egui::Ui,
    title: &str,
    count: &str,
    selected: bool,
    text: Color32,
    accent: Color32,
    muted: Color32,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
    if selected || response.hovered() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::ZERO,
            if selected {
                ROW_ACTIVE
            } else {
                Color32::from_white_alpha(12)
            },
        );
    }
    if selected {
        ui.painter().rect_filled(
            Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
            CornerRadius::ZERO,
            accent,
        );
    }
    let font = FontId::proportional(14.0);
    ui.painter().text(
        rect.left_center() + Vec2::new(12.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        font.clone(),
        if selected {
            AMBER
        } else {
            text
        },
    );
    ui.painter().text(
        rect.right_center() + Vec2::new(-12.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        count,
        font,
        muted,
    );
    response
}

fn ctx_header(ui: &mut egui::Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(
        rect.left_center() + Vec2::new(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        FontId::proportional(12.0),
        TEXT_MUTED,
    );
    ui.painter().line_segment(
        [
            egui::pos2(rect.left() + 4.0, rect.bottom() - 1.0),
            egui::pos2(rect.right() - 4.0, rect.bottom() - 1.0),
        ],
        Stroke::new(1.0, BORDER),
    );
}

fn ctx_menu_item(ui: &mut egui::Ui, label: &str, has_arrow: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, ROW_ACTIVE);
    }
    let fg = if response.hovered() {
        AMBER
    } else {
        TEXT_PRIMARY
    };
    ui.painter().text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        fg,
    );
    if has_arrow {
        let arrow = Rect::from_center_size(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            Vec2::splat(9.0),
        );
        paint_icon(ui.painter(), arrow, Icon::Right, fg);
    }
    response
}

fn playlist_check_row(
    ui: &mut egui::Ui,
    name: &str,
    count: Option<usize>,
    membership: PlaylistMembership,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, ROW_ACTIVE);
    }
    let box_rect = Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.center().y - 7.0),
        Vec2::splat(14.0),
    );
    ui.painter().rect_filled(box_rect, CornerRadius::ZERO, SLOT_BG);
    ui.painter().rect_stroke(
        box_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
    match membership {
        PlaylistMembership::All => {
            let p1 = box_rect.min + Vec2::new(3.0, 7.2);
            let p2 = box_rect.min + Vec2::new(5.8, 10.2);
            let p3 = box_rect.min + Vec2::new(11.0, 3.8);
            let stroke = Stroke::new(1.8, ACCENT);
            ui.painter().line_segment([p1, p2], stroke);
            ui.painter().line_segment([p2, p3], stroke);
        }
        PlaylistMembership::Some => {
            let y = box_rect.center().y;
            ui.painter().line_segment(
                [egui::pos2(box_rect.left() + 3.0, y), egui::pos2(box_rect.right() - 3.0, y)],
                Stroke::new(1.8, AMBER),
            );
        }
        PlaylistMembership::None => {}
    }
    let fg = if membership == PlaylistMembership::All || response.hovered() {
        AMBER
    } else {
        TEXT_PRIMARY
    };
    ui.painter().text(
        egui::pos2(box_rect.right() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.0),
        fg,
    );
    if let Some(count) = count {
        ui.painter().text(
            rect.right_center() + Vec2::new(-8.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            count.to_string(),
            FontId::proportional(12.0),
            TEXT_MUTED,
        );
    }
    response
}

#[derive(Clone, Copy, Default)]
struct WheelInertia {
    vel_y: f32,
    outer_rect: Option<Rect>,
    offset_y: f32,
    max_offset_y: f32,
    last_time: f64,
}

impl WheelInertia {
    fn step(&mut self, inertial_offset_pt: f32, direct_offset_pt: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.05);
        if direct_offset_pt != 0.0 {
            self.vel_y = 0.0;
            return direct_offset_pt;
        }
        if inertial_offset_pt != 0.0 {
            if self.vel_y != 0.0 && self.vel_y.signum() != inertial_offset_pt.signum() {
                self.vel_y = 0.0;
            }
            self.vel_y = (self.vel_y + inertial_offset_pt / SCROLL_INERTIA_DECAY)
                .clamp(-SCROLL_MAX_VEL, SCROLL_MAX_VEL);
        }
        if self.vel_y == 0.0 {
            return 0.0;
        }
        let remaining = self.vel_y.abs() * SCROLL_INERTIA_DECAY;
        if remaining < SCROLL_STOP_DISTANCE || !remaining.is_finite() {
            let final_step = if remaining.is_finite() {
                self.vel_y * SCROLL_INERTIA_DECAY
            } else {
                0.0
            };
            self.vel_y = 0.0;
            return final_step;
        }
        let new_vel = self.vel_y * (-dt / SCROLL_INERTIA_DECAY).exp();
        let step = SCROLL_INERTIA_DECAY * (self.vel_y - new_vel);
        self.vel_y = new_vel;
        step
    }
}

fn wheel_inertia_id(salt: &str) -> egui::Id {
    egui::Id::unique(("kaltvox-wheel-inertia", salt))
}

fn current_scroll_vel_y(ctx: &egui::Context, salt: &str) -> f32 {
    ctx.data(|d| d.get_temp::<WheelInertia>(wheel_inertia_id(salt))).map(|s| s.vel_y).unwrap_or(0.0)
}

fn reset_scroll_inertia(ctx: &egui::Context, salt: &str) {
    let id = wheel_inertia_id(salt);
    ctx.data_mut(|d| {
        if let Some(mut state) = d.get_temp::<WheelInertia>(id) {
            state.vel_y = 0.0;
            d.insert_temp(id, state);
        }
    });
}

fn read_wheel_offset_y(ui: &egui::Ui, hover_rect: Rect, viewport_h: f32) -> (f32, f32) {
    if !ui.is_enabled() || !ui.rect_contains_pointer(hover_rect) || ui.ctx().dragged_id().is_some()
    {
        return (0.0, 0.0);
    }
    let pass = ui.ctx().cumulative_pass_nr();
    let consumed_id = egui::Id::unique("kaltvox-wheel-consumed-pass");
    if ui.ctx().data(|d| d.get_temp::<u64>(consumed_id)) == Some(pass) {
        return (0.0, 0.0);
    }
    let input_options = ui.ctx().options(|o| o.input_options);
    let (inertial, direct) = ui.input(|i| {
        let mut inertial = 0.0f32;
        let mut direct = 0.0f32;
        for event in &i.events {
            let egui::Event::MouseWheel {
                unit,
                delta,
                phase,
                source,
                modifiers,
            } = event
            else {
                continue;
            };
            if modifiers.matches_any(input_options.zoom_modifier)
                || matches!(phase, egui::TouchPhase::End | egui::TouchPhase::Cancel)
            {
                continue;
            }
            let pts = match unit {
                egui::MouseWheelUnit::Point => *delta,
                egui::MouseWheelUnit::Line => *delta * input_options.line_scroll_speed,
                egui::MouseWheelUnit::Page => *delta * viewport_h,
            };
            let raw_y = if pts.y != 0.0 {
                pts.y
            } else {
                pts.x
            };
            let off = -raw_y * SCROLL_SENSITIVITY;
            if matches!(source, egui::MouseWheelSource::Momentum) {
                direct += off;
            } else {
                inertial += off;
            }
        }
        (inertial, direct)
    });
    if inertial != 0.0 || direct != 0.0 {
        ui.ctx().data_mut(|d| d.insert_temp(consumed_id, pass));
        ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    }
    (inertial, direct)
}

fn prepare_inertial_scroll(
    ui: &egui::Ui,
    salt: &str,
    max_height: Option<f32>,
) -> (WheelInertia, f32, f32) {
    let id = wheel_inertia_id(salt);
    let mut inertia = ui.ctx().data(|d| d.get_temp::<WheelInertia>(id)).unwrap_or_default();
    let (now, dt) = ui.input(|i| (i.time, i.stable_dt));
    if inertia.last_time > 0.0 && (now - inertia.last_time) > 0.15 {
        inertia.vel_y = 0.0;
    }
    inertia.last_time = now;
    let hover_rect = inertia.outer_rect.unwrap_or_else(|| {
        let mut r = ui.available_rect_before_wrap();
        if let Some(mh) = max_height {
            r.set_height(r.height().min(mh));
        }
        r
    });
    let (inertial_pt, direct_pt) =
        read_wheel_offset_y(ui, hover_rect, hover_rect.height().max(100.0));
    if ui.ctx().dragged_id().is_some() {
        inertia.vel_y = 0.0;
    }
    let prev_offset = inertia.offset_y;
    let step_y = inertia.step(inertial_pt, direct_pt, dt);
    (inertia, prev_offset, step_y)
}

fn finish_inertial_scroll<R>(
    ui: &egui::Ui,
    salt: &str,
    mut inertia: WheelInertia,
    prev_offset: f32,
    step_y: f32,
    out: &egui::scroll_area::ScrollAreaOutput<R>,
) {
    let actual_offset = out.state.clamped_offset().y;
    let max_offset = (out.content_size.y - out.inner_rect.height()).max(0.0);
    let expected = (prev_offset + step_y).clamp(0.0, max_offset);
    if (actual_offset - expected).abs() > 2.5 {
        inertia.vel_y = 0.0;
    }
    if max_offset <= 0.0
        || (actual_offset <= 0.0 && inertia.vel_y < 0.0)
        || (actual_offset >= max_offset && inertia.vel_y > 0.0)
    {
        inertia.vel_y = 0.0;
    }
    inertia.offset_y = actual_offset;
    inertia.max_offset_y = max_offset;
    inertia.outer_rect = Some(Rect::from_min_max(
        out.inner_rect.min,
        egui::pos2(out.inner_rect.right() + 18.0, out.inner_rect.bottom()),
    ));
    if inertia.vel_y.abs() > 0.01 {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| d.insert_temp(wheel_inertia_id(salt), inertia));
}

fn inertial_scroll_show<R>(
    ui: &mut egui::Ui,
    salt: &str,
    auto_shrink: [bool; 2],
    max_height: Option<f32>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    apply_factorio_scroll(ui);
    let (inertia, prev_offset, step_y) = prepare_inertial_scroll(ui, salt, max_height);
    let mut area = egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink(auto_shrink)
        .wheel_scroll_multiplier(Vec2::ZERO)
        .animated(false);
    if let Some(mh) = max_height {
        area = area.max_height(mh);
    }
    let out = area.show(ui, |ui| {
        if step_y.abs() > 0.001 {
            ui.scroll_with_delta_animation(
                Vec2::new(0.0, -step_y),
                egui::style::ScrollAnimation::none(),
            );
        }
        add_contents(ui)
    });
    finish_inertial_scroll(ui, salt, inertia, prev_offset, step_y, &out);
    out
}

fn inertial_scroll_show_rows<R>(
    ui: &mut egui::Ui,
    salt: &str,
    row_height: f32,
    total_rows: usize,
    mut add_contents: impl FnMut(&mut egui::Ui, std::ops::Range<usize>) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    apply_factorio_scroll(ui);
    let (inertia, prev_offset, step_y) = prepare_inertial_scroll(ui, salt, None);
    let out = egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .wheel_scroll_multiplier(Vec2::ZERO)
        .animated(false)
        .show_rows(ui, row_height, total_rows, |ui, row_range| {
            if step_y.abs() > 0.001 {
                ui.scroll_with_delta_animation(
                    Vec2::new(0.0, -step_y),
                    egui::style::ScrollAnimation::none(),
                );
            }
            add_contents(ui, row_range)
        });
    finish_inertial_scroll(ui, salt, inertia, prev_offset, step_y, &out);
    out
}

fn apply_factorio_scroll(ui: &mut egui::Ui) {
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = 10.0;
    scroll.bar_inner_margin = 6.0;
    scroll.bar_outer_margin = 0.0;
    scroll.handle_min_length = 24.0;
    scroll.foreground_color = false;
    let style = ui.style_mut();
    style.spacing.scroll = scroll;
    style.visuals.extreme_bg_color = SLOT_BG;
    style.visuals.widgets.inactive.bg_fill = SCROLL_THUMB;
    style.visuals.widgets.inactive.weak_bg_fill = SCROLL_THUMB;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.hovered.bg_fill = SCROLL_THUMB_HOVER;
    style.visuals.widgets.hovered.weak_bg_fill = SCROLL_THUMB_HOVER;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.active.bg_fill = ACCENT;
    style.visuals.widgets.active.weak_bg_fill = ACCENT;
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, BORDER);
    style.visuals.widgets.active.corner_radius = CornerRadius::ZERO;
}

fn meter(ui: &mut egui::Ui, width: f32, frac: f32, accent: Color32, track: Color32) -> Option<f32> {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 16.0), Sense::click_and_drag());
    let shown = if response.dragged() || response.clicked() {
        let x = response.interact_pointer_pos().map(|pointer| pointer.x).unwrap_or(rect.left());
        ((x - rect.left()) / rect.width()).clamp(0.0, 1.0)
    } else {
        frac.clamp(0.0, 1.0)
    };
    paint_meter(ui.painter(), rect, shown, accent, track);
    if response.dragged() || response.clicked() {
        Some(shown)
    } else {
        None
    }
}

fn paint_meter(painter: &egui::Painter, rect: Rect, frac: f32, accent: Color32, track: Color32) {
    painter.rect_filled(rect, CornerRadius::ZERO, track);
    let fill = Rect::from_min_size(
        rect.min,
        Vec2::new(rect.width() * frac.clamp(0.0, 1.0), rect.height()),
    );
    painter.rect_filled(fill, CornerRadius::ZERO, accent);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, rgb(0x12, 0x0e, 0x0b)),
        egui::StrokeKind::Inside,
    );
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, color: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    paint_button_face(ui.painter(), rect, &response);
    paint_icon(ui.painter(), rect.shrink(8.0), icon, color);
    response.clicked()
}

fn chrome(ui: &mut egui::Ui, rect: Rect, id: &str, icon: Icon, color: Color32) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    paint_button_face(ui.painter(), rect, &response);
    paint_icon(ui.painter(), rect.shrink(8.0), icon, color);
    response.clicked()
}

fn paint_button_face(painter: &egui::Painter, rect: Rect, response: &egui::Response) {
    let fill = if response.hovered() {
        BUTTON_HOVER
    } else {
        BUTTON_FACE
    };
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
}

#[derive(Clone, Copy)]
enum Icon {
    Gear,
    Min,
    Max,
    Close,
    Prev,
    Play,
    Pause,
    Next,
    Plus,
    Pencil,
    More,
    Down,
    Right,
}

fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    match icon {
        Icon::Min => {
            let y = rect.center().y;
            painter.line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], stroke);
        }
        Icon::Max => {
            painter.rect_stroke(rect, CornerRadius::ZERO, stroke, egui::StrokeKind::Inside);
        }
        Icon::Close => {
            painter.line_segment([rect.left_top(), rect.right_bottom()], stroke);
            painter.line_segment([rect.right_top(), rect.left_bottom()], stroke);
        }
        Icon::Gear => {
            let center = rect.center();
            let radius = rect.width().min(rect.height()) * 0.24;
            painter.circle_stroke(center, radius, Stroke::new(1.5, color));
            for index in 0..8 {
                let angle = index as f32 * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment(
                    [center + dir * (radius + 0.5), center + dir * (radius + 2.6)],
                    Stroke::new(1.6, color),
                );
            }
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![rect.left_top(), rect.left_bottom(), rect.right_center()],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            let w = rect.width() * 0.28;
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(w, rect.height())),
                CornerRadius::ZERO,
                color,
            );
            painter.rect_filled(
                Rect::from_min_size(
                    egui::pos2(rect.right() - w, rect.top()),
                    Vec2::new(w, rect.height()),
                ),
                CornerRadius::ZERO,
                color,
            );
        }
        Icon::Prev => {
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(rect.width() * 0.18, rect.height())),
                CornerRadius::ZERO,
                color,
            );
            let body = Rect::from_min_max(
                egui::pos2(rect.left() + rect.width() * 0.28, rect.top()),
                rect.right_bottom(),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![body.right_top(), body.right_bottom(), body.left_center()],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Plus => {
            let mid = rect.center();
            painter.line_segment(
                [egui::pos2(rect.left(), mid.y), egui::pos2(rect.right(), mid.y)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(mid.x, rect.top()), egui::pos2(mid.x, rect.bottom())],
                stroke,
            );
        }
        Icon::Pencil => {
            let bl = rect.left_bottom();
            let tr = rect.right_top();
            let axis = (tr - bl).normalized();
            let perp = Vec2::new(-axis.y, axis.x) * 2.1;
            let body_start = bl + axis * 3.2;
            let body_end = tr - axis * 0.8;
            painter.add(egui::Shape::convex_polygon(
                vec![body_start + perp, body_end + perp, body_end - perp, body_start - perp],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![bl, body_start + perp * 0.85, body_start - perp * 0.85],
                color,
                Stroke::NONE,
            ));
        }
        Icon::More => {
            for index in 0..3 {
                painter.circle_filled(
                    rect.left_center() + Vec2::new(rect.width() * (0.2 + index as f32 * 0.3), 0.0),
                    1.3,
                    color,
                );
            }
        }
        Icon::Down => {
            painter.add(egui::Shape::convex_polygon(
                vec![rect.left_top(), rect.right_top(), rect.center_bottom()],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Right => {
            painter.add(egui::Shape::convex_polygon(
                vec![rect.left_top(), rect.left_bottom(), rect.right_center()],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Next => {
            painter.rect_filled(
                Rect::from_min_size(
                    egui::pos2(rect.right() - rect.width() * 0.18, rect.top()),
                    Vec2::new(rect.width() * 0.18, rect.height()),
                ),
                CornerRadius::ZERO,
                color,
            );
            let body = Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right() - rect.width() * 0.28, rect.bottom()),
            );
            painter.add(egui::Shape::convex_polygon(
                vec![body.left_top(), body.left_bottom(), body.right_center()],
                color,
                Stroke::NONE,
            ));
        }
    }
}

fn paint_plate(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    border: Color32,
    border_px: f32,
    opacity: f32,
) {
    if border_px <= 0.0 {
        painter.rect_filled(rect, CornerRadius::ZERO, mul(fill, opacity));
        return;
    }
    let dark = mul(border, opacity);
    painter.rect_filled(rect, CornerRadius::ZERO, dark);
    painter.rect_filled(rect.shrink(border_px), CornerRadius::ZERO, mul(fill, opacity));
}

fn resize_edges(ctx: &egui::Context, rect: Rect) {
    let Some(pos) = ctx.input(|input| input.pointer.hover_pos()) else {
        return;
    };
    let margin = 6.0;
    let left = pos.x <= rect.left() + margin;
    let right = pos.x >= rect.right() - margin;
    let top = pos.y <= rect.top() + margin;
    let bottom = pos.y >= rect.bottom() - margin;
    let Some((dir, cursor)) = (match (left, right, top, bottom) {
        (true, false, true, false) => {
            Some((egui::viewport::ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest))
        }
        (false, true, true, false) => {
            Some((egui::viewport::ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast))
        }
        (true, false, false, true) => {
            Some((egui::viewport::ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest))
        }
        (false, true, false, true) => {
            Some((egui::viewport::ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast))
        }
        (true, false, false, false) => {
            Some((egui::viewport::ResizeDirection::West, CursorIcon::ResizeWest))
        }
        (false, true, false, false) => {
            Some((egui::viewport::ResizeDirection::East, CursorIcon::ResizeEast))
        }
        (false, false, true, false) => {
            Some((egui::viewport::ResizeDirection::North, CursorIcon::ResizeNorth))
        }
        (false, false, false, true) => {
            Some((egui::viewport::ResizeDirection::South, CursorIcon::ResizeSouth))
        }
        _ => None,
    }) else {
        return;
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|input| input.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

fn factorio_visuals(bg: Color32, text: Color32, accent: Color32) -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    let button = lighten(bg, 36);
    let slot = darken(bg, 18);
    visuals.panel_fill = bg;
    visuals.window_fill = bg;
    visuals.extreme_bg_color = slot;
    visuals.faint_bg_color = lighten(bg, 8);
    visuals.text_edit_bg_color = Some(slot);
    visuals.hyperlink_color = accent;
    visuals.warn_fg_color = accent;
    visuals.error_fg_color = rgb(0xe8, 0x5d, 0x4c);
    visuals.override_text_color = Some(text);
    visuals.window_stroke = Stroke::new(1.0, darken(bg, 30));
    visuals.selection.bg_fill = accent.gamma_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, accent);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.slider_trailing_fill = true;
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::ZERO;
    }
    visuals.widgets.noninteractive.bg_fill = bg;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, darken(bg, 28));
    visuals.widgets.inactive.bg_fill = button;
    visuals.widgets.inactive.weak_bg_fill = button;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, darken(bg, 36));
    visuals.widgets.hovered.bg_fill = lighten(button, 18);
    visuals.widgets.hovered.weak_bg_fill = lighten(button, 18);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.active.bg_fill = accent.gamma_multiply(0.7);
    visuals.widgets.active.weak_bg_fill = accent.gamma_multiply(0.55);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, rgb(0x1c, 0x12, 0x08));
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.open.bg_fill = button;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, text);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, accent);
    visuals
}

fn paint_color(block: &Block, key: &str) -> Option<Color32> {
    config::color(block, key).map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn lighten(color: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r().saturating_add(amount),
        color.g().saturating_add(amount),
        color.b().saturating_add(amount),
        color.a(),
    )
}

fn darken(color: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r().saturating_sub(amount),
        color.g().saturating_sub(amount),
        color.b().saturating_sub(amount),
        color.a(),
    )
}

fn mul(color: Color32, opacity: f32) -> Color32 {
    color.gamma_multiply(opacity)
}

const DONUT_COLS: usize = 52;
const DONUT_ROWS: usize = 26;
const DONUT_BASE_FONT: f32 = 13.0;
const DONUT_MIN_FONT: f32 = 4.0;

struct ScanLayout {
    title_top: f32,
    donut_rect: Rect,
    bar_rect: Rect,
    caption_top: f32,
    font_size: f32,
}

fn compute_scan_layout(
    rect: Rect,
    title_h: f32,
    caption_h: f32,
    grid_w_base: f32,
    grid_h_base: f32,
) -> ScanLayout {
    const TOP_PAD: f32 = 8.0;
    const TITLE_GAP: f32 = 8.0;
    const BOTTOM_PAD: f32 = 4.0;
    const CAPTION_GAP: f32 = 6.0;
    const BAR_H: f32 = 14.0;
    const BAR_TOP_GAP: f32 = 10.0;

    let title_top = rect.top() + TOP_PAD;
    let caption_top = (rect.bottom() - BOTTOM_PAD - caption_h).max(rect.top());
    let bar_bottom = (caption_top - CAPTION_GAP).max(rect.top() + BAR_H);
    let bar_w = (rect.width() - 16.0).max(0.0).min(rect.width());
    let bar_rect = Rect::from_min_max(
        egui::pos2(rect.center().x - bar_w * 0.5, (bar_bottom - BAR_H).max(rect.top())),
        egui::pos2(rect.center().x + bar_w * 0.5, bar_bottom),
    );
    let donut_top = rect.top() + TOP_PAD + title_h + TITLE_GAP;
    let donut_bottom = (bar_rect.top() - BAR_TOP_GAP).max(donut_top);
    let donut_left = (rect.left() + 8.0).min(rect.center().x);
    let donut_right = (rect.right() - 8.0).max(rect.center().x);
    let donut_rect = Rect::from_min_max(
        egui::pos2(donut_left, donut_top),
        egui::pos2(donut_right, donut_bottom),
    );
    let avail_w = (donut_rect.width() - 4.0).max(1.0);
    let avail_h = (donut_rect.height() - 4.0).max(1.0);
    let fit_scale = (avail_w / grid_w_base.max(1.0)).min(avail_h / grid_h_base.max(1.0)).min(1.0);
    let font_size = (DONUT_BASE_FONT * fit_scale).clamp(DONUT_MIN_FONT, DONUT_BASE_FONT);

    ScanLayout {
        title_top,
        donut_rect,
        bar_rect,
        caption_top,
        font_size,
    }
}

fn ascii_donut_with_aspect(time: f64, char_aspect: f64) -> String {
    let angle_a = time * 1.4;
    let angle_b = time * 0.9;
    let (sin_a, cos_a) = angle_a.sin_cos();
    let (sin_b, cos_b) = angle_b.sin_cos();
    let aspect = if char_aspect.is_finite() {
        char_aspect.clamp(1.2, 2.5)
    } else {
        2.0
    };
    let cx = (DONUT_COLS - 1) as f64 * 0.5;
    let cy = (DONUT_ROWS - 1) as f64 * 0.5;
    const MAX_PROJ: f64 = 0.75;
    let max_scale_y = (cy - 1.5) / MAX_PROJ;
    let max_scale_x = (cx - 1.5) / MAX_PROJ;
    let scale_y = max_scale_y.min(max_scale_x / aspect);
    let scale_x = scale_y * aspect;
    const SHADE: [char; 12] = ['.', ',', '-', '~', ':', ';', '=', '!', '*', '#', '$', '@'];
    let mut cells = vec![vec![' '; DONUT_COLS]; DONUT_ROWS];
    let mut depth = vec![vec![0.0f32; DONUT_COLS]; DONUT_ROWS];
    let mut theta = 0.0f64;
    while theta < std::f64::consts::TAU {
        let (sin_t, cos_t) = theta.sin_cos();
        let mut phi = 0.0f64;
        while phi < std::f64::consts::TAU {
            let (sin_p, cos_p) = phi.sin_cos();
            let height = cos_t + 2.0;
            let denom = sin_p * height * sin_a + sin_t * cos_a + 5.0;
            let distance = 1.0 / denom;
            let turn = sin_p * height * cos_a - sin_t * sin_a;
            let x =
                (cx + scale_x * distance * (cos_p * height * cos_b - turn * sin_b)).round() as i32;
            let y =
                (cy + scale_y * distance * (cos_p * height * sin_b + turn * cos_b)).round() as i32;
            let light = 8.0
                * ((sin_t * sin_a - sin_p * cos_t * cos_a) * cos_b
                    - sin_p * cos_t * sin_a
                    - sin_t * cos_a
                    - cos_p * cos_t * sin_b);
            if (0..DONUT_COLS as i32).contains(&x) && (0..DONUT_ROWS as i32).contains(&y) {
                let (x, y) = (x as usize, y as usize);
                if distance as f32 > depth[y][x] {
                    depth[y][x] = distance as f32;
                    let index = light.clamp(0.0, (SHADE.len() - 1) as f64) as usize;
                    cells[y][x] = SHADE[index];
                }
            }
            phi += 0.04;
        }
        theta += 0.09;
    }
    cells.into_iter().map(|row| row.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
}

#[allow(dead_code)]
fn ascii_donut(time: f64) -> String {
    ascii_donut_with_aspect(time, 2.0)
}

fn clock(secs: f64) -> String {
    let secs = secs.max(0.0).floor() as u64;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, (secs / 60) % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn format_freq_label(hz: f32) -> String {
    if hz < 1000.0 {
        format!("{}", hz.round() as u32)
    } else if hz < 9950.0 {
        let k = (hz / 100.0).round() / 10.0;
        let text = format!("{k:.1}");
        format!("{}k", text.trim_end_matches(".0"))
    } else {
        format!("{}k", (hz / 1000.0).round() as u32)
    }
}

fn format_freq_tooltip(hz: f32) -> String {
    if hz < 1000.0 {
        format!("{} Hz", hz.round() as u32)
    } else {
        let k = (hz / 100.0).round() / 10.0;
        let text = format!("{k:.1}");
        format!("{} kHz", text.trim_end_matches(".0"))
    }
}

fn paint_image_cover(painter: &egui::Painter, rect: Rect, texture: &egui::TextureHandle) {
    let [width, height] = texture.resolution();
    if width == 0 || height == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let tex_aspect = width as f32 / height as f32;
    let dst_aspect = rect.width() / rect.height();
    let uv = if tex_aspect > dst_aspect {
        let vis_w = (dst_aspect / tex_aspect).clamp(0.0, 1.0);
        let pad = (1.0 - vis_w) * 0.5;
        Rect::from_min_max(egui::pos2(pad, 0.0), egui::pos2(1.0 - pad, 1.0))
    } else {
        let vis_h = (tex_aspect / dst_aspect).clamp(0.0, 1.0);
        let pad = (1.0 - vis_h) * 0.5;
        Rect::from_min_max(egui::pos2(0.0, pad), egui::pos2(1.0, 1.0 - pad))
    };
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

fn format_blur(value: f32) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 0.01 {
        format!("{}", rounded.round() as i32)
    } else {
        format!("{rounded:.1}")
    }
}

fn factorio_param_slider(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    current: f32,
    range: std::ops::RangeInclusive<f32>,
    draft: &mut String,
    unit: &str,
    integer: bool,
) -> (Option<f32>, bool) {
    let (min, max) = (*range.start(), *range.end());
    let span = (max - min).max(0.0001);
    ui.label(egui::RichText::new(label).size(13.0).color(TEXT_SECONDARY));
    ui.add_space(2.0);
    let mut new_val: Option<f32> = None;
    let mut commit = false;
    ui.horizontal(|ui| {
        let unit_w = 22.0;
        let input_w = 54.0;
        let bar_w = (ui.available_width() - input_w - unit_w - 16.0).max(80.0);
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(bar_w, 16.0), Sense::click_and_drag());
        let frac = if bar_resp.dragged() || bar_resp.clicked() {
            let x = bar_resp.interact_pointer_pos().map(|p| p.x).unwrap_or(bar_rect.left());
            ((x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0)
        } else {
            ((current - min) / span).clamp(0.0, 1.0)
        };
        paint_meter(ui.painter(), bar_rect, frac, ACCENT, SLOT_BG);
        if bar_resp.dragged() || bar_resp.clicked() {
            let raw = min + frac * span;
            let snapped = if integer {
                raw.round()
            } else {
                (raw * 10.0).round() / 10.0
            }
            .clamp(min, max);
            if (snapped - current).abs() > 0.001 {
                new_val = Some(snapped);
                *draft = if integer {
                    format!("{}", snapped.round() as i32)
                } else {
                    format_blur(snapped)
                };
            }
        }
        if bar_resp.drag_stopped() || (bar_resp.clicked() && !bar_resp.dragged()) {
            commit = true;
        }
        let edit_resp = ui.add(
            egui::TextEdit::singleline(draft).id(ui.scope_id().with(id)).desired_width(input_w),
        );
        let normalized = draft.trim().replace(',', ".");
        if edit_resp.changed() {
            if let Ok(parsed) = normalized.parse::<f32>() {
                let clamped = if integer {
                    parsed.round()
                } else {
                    (parsed * 10.0).round() / 10.0
                }
                .clamp(min, max);
                new_val = Some(clamped);
            }
        }
        let submitted = edit_resp.lost_focus();
        if submitted {
            if let Ok(parsed) = normalized.parse::<f32>() {
                let clamped = if integer {
                    parsed.round()
                } else {
                    (parsed * 10.0).round() / 10.0
                }
                .clamp(min, max);
                new_val = Some(clamped);
            }
            commit = true;
        }
        ui.label(egui::RichText::new(unit).size(12.0).color(TEXT_MUTED));
    });
    (new_val, commit)
}

fn resample_and_blur_cover(
    image: &image::DynamicImage,
    target_px: u32,
    sigma_px: f32,
) -> image::RgbaImage {
    let w = image.width();
    let h = image.height();
    let side = w.min(h).max(1);
    let cropped = image.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    let target = target_px.max(1);
    let rgba = image::imageops::resize(
        &cropped.to_rgba8(),
        target,
        target,
        image::imageops::FilterType::CatmullRom,
    );
    if sigma_px > 0.01 {
        image::imageops::blur(&rgba, sigma_px)
    } else {
        rgba
    }
}

fn decode_cover(ctx: &egui::Context, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let image = image::load_from_memory(bytes).ok()?;
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture("kaltvox-cover", color, egui::TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_and_blur_cover_crops_square_and_respects_sigma() {
        let src = image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(200, 120, |x, y| {
            image::Rgba([
                if x % 2 == 0 {
                    255
                } else {
                    0
                },
                (y % 256) as u8,
                80,
                255,
            ])
        }));
        let sharp = resample_and_blur_cover(&src, 36, 0.0);
        assert_eq!(sharp.dimensions(), (36, 36));
        let blurred = resample_and_blur_cover(&src, 36, 2.0);
        assert_eq!(blurred.dimensions(), (36, 36));
        assert_ne!(sharp.as_raw(), blurred.as_raw());
    }

    #[test]
    fn ascii_donut_never_clips_or_changes_grid_dimensions() {
        for &aspect in &[1.5, 1.94, 2.0, 2.4] {
            for step in 0..120 {
                let t = step as f64 * 0.13;
                let frame = ascii_donut_with_aspect(t, aspect);
                let lines: Vec<&str> = frame.split('\n').collect();
                assert_eq!(lines.len(), DONUT_ROWS, "aspect={aspect} t={t}");
                let mut non_space = 0usize;
                for (r, line) in lines.iter().enumerate() {
                    let chars: Vec<char> = line.chars().collect();
                    assert_eq!(chars.len(), DONUT_COLS, "aspect={aspect} t={t} row={r}");
                    if r == 0 || r == DONUT_ROWS - 1 {
                        assert!(
                            chars.iter().all(|&c| c == ' '),
                            "vertical clip at aspect={aspect} t={t} row={r}: {line:?}"
                        );
                    }
                    assert_eq!(chars[0], ' ', "left clip at aspect={aspect} t={t} row={r}");
                    assert_eq!(
                        chars[DONUT_COLS - 1],
                        ' ',
                        "right clip at aspect={aspect} t={t} row={r}"
                    );
                    non_space += chars.iter().filter(|&&c| c != ' ').count();
                }
                assert!(non_space > 0, "empty donut frame at aspect={aspect} t={t}");
            }
        }
    }

    #[test]
    fn scan_layout_anchors_bar_to_bottom_and_shrinks_donut_font_when_tight() {
        let title_h = 16.0;
        let caption_h = 14.0;
        let grid_w_base = 400.0;
        let grid_h_base = 380.0;

        let large = Rect::from_min_size(egui::pos2(0.0, 0.0), Vec2::new(684.0, 568.0));
        let layout_large = compute_scan_layout(large, title_h, caption_h, grid_w_base, grid_h_base);
        assert!(
            (large.bottom() - layout_large.bar_rect.bottom() - (4.0 + caption_h + 6.0)).abs()
                < 0.01
        );
        assert!(layout_large.donut_rect.top() >= layout_large.title_top + title_h);
        assert!(layout_large.donut_rect.bottom() <= layout_large.bar_rect.top());
        assert!((layout_large.font_size - DONUT_BASE_FONT).abs() < 0.01);

        for size in [Vec2::new(280.0, 220.0), Vec2::new(180.0, 450.0)] {
            let tight = Rect::from_min_size(egui::pos2(10.0, 20.0), size);
            let layout = compute_scan_layout(tight, title_h, caption_h, grid_w_base, grid_h_base);
            assert!(layout.font_size < DONUT_BASE_FONT, "size={size:?}");
            assert!(layout.font_size >= DONUT_MIN_FONT, "size={size:?}");
            let scale = layout.font_size / DONUT_BASE_FONT;
            let scaled_w = grid_w_base * scale;
            let scaled_h = grid_h_base * scale;
            assert!(scaled_w <= layout.donut_rect.width(), "size={size:?}");
            assert!(scaled_h <= layout.donut_rect.height(), "size={size:?}");
            assert!(layout.bar_rect.left() >= tight.left());
            assert!(layout.bar_rect.right() <= tight.right());
            assert!(layout.bar_rect.bottom() <= tight.bottom());
        }
    }

    #[test]
    fn wheel_inertia_doubles_sensitivity_decays_and_reverses() {
        let impulse = 40.0 * SCROLL_SENSITIVITY; // 1 line notch * 2.0 = 80.0 pt
        for &dt in &[1.0 / 60.0, 1.0 / 144.0] {
            let mut state = WheelInertia::default();
            let mut total = state.step(impulse, 0.0, dt);
            let mut prev_vel = state.vel_y;
            let mut frames = 1usize;
            while state.vel_y != 0.0 && frames < 1000 {
                let s = state.step(0.0, 0.0, dt);
                total += s;
                assert!(state.vel_y <= prev_vel, "velocity must decay monotonically");
                prev_vel = state.vel_y;
                frames += 1;
            }
            assert!((total - impulse).abs() < 0.1, "dt={dt}: total={total}, expected={impulse}");
            assert!(frames > 10, "dt={dt}: expected inertial tail, got {frames} frames");
        }

        let mut rev = WheelInertia::default();
        let _ = rev.step(impulse, 0.0, 1.0 / 60.0);
        assert!(rev.vel_y > 0.0);
        let _ = rev.step(-impulse, 0.0, 1.0 / 60.0);
        assert!(rev.vel_y < 0.0, "opposite impulse must reverse immediately");
    }
}
