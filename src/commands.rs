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

//! Tauri IPC command surface forwarding requests to `AppBackend`.

use tauri::State;

use crate::backend::{
    self, AppBackend, BootstrapDto, ConfigDto, LibraryDto, LoadedMetadataDto, PickedCoverDto,
    TrackMetadataDto, VisualizerDto,
};

#[tauri::command]
pub fn get_bootstrap(backend: State<'_, AppBackend>) -> Result<BootstrapDto, String> {
    backend.bootstrap()
}

#[tauri::command]
pub fn get_library(backend: State<'_, AppBackend>) -> Result<LibraryDto, String> {
    backend.get_library()
}

#[tauri::command]
pub fn get_config(backend: State<'_, AppBackend>) -> Result<ConfigDto, String> {
    backend.get_config()
}

#[tauri::command]
pub fn get_visualizer_levels(backend: State<'_, AppBackend>) -> VisualizerDto {
    backend.visualizer_levels()
}

#[tauri::command]
pub fn toggle_play(backend: State<'_, AppBackend>) {
    backend.toggle_play();
}

#[tauri::command]
pub fn next_track(backend: State<'_, AppBackend>) {
    backend.next_track();
}

#[tauri::command]
pub fn prev_track(backend: State<'_, AppBackend>) {
    backend.prev_track();
}

#[tauri::command]
pub fn seek_frac(backend: State<'_, AppBackend>, frac: f32) {
    backend.seek_frac(frac);
}

#[tauri::command]
pub fn play_row(backend: State<'_, AppBackend>, row: usize) {
    backend.play_row(row);
}

#[tauri::command]
pub fn play_library_track(backend: State<'_, AppBackend>, index: usize) {
    backend.play_library_track(index);
}

#[tauri::command]
pub fn play_indices(backend: State<'_, AppBackend>, indices: Vec<usize>, start: usize) {
    backend.play_indices(indices, start);
}

#[tauri::command]
pub fn play_playlist(backend: State<'_, AppBackend>, index: usize) {
    backend.play_playlist(index);
}

#[tauri::command]
pub fn preview_volume(backend: State<'_, AppBackend>, volume: f32) {
    backend.preview_volume(volume);
}

#[tauri::command]
pub fn commit_volume(backend: State<'_, AppBackend>) {
    backend.commit_volume();
}

#[tauri::command]
pub fn select_playlist(backend: State<'_, AppBackend>, index: Option<usize>) {
    backend.select_playlist(index);
}

#[tauri::command]
pub fn create_playlist(backend: State<'_, AppBackend>, name: String) -> Result<(), String> {
    backend.create_playlist(name)
}

#[tauri::command]
pub fn delete_playlist(backend: State<'_, AppBackend>, index: usize) -> Result<bool, String> {
    backend.delete_playlist(index)
}

#[tauri::command]
pub fn add_playing(backend: State<'_, AppBackend>) {
    backend.add_playing();
}

#[tauri::command]
pub fn toggle_tracks_in_playlist(
    backend: State<'_, AppBackend>,
    playlist_index: usize,
    track_indices: Vec<usize>,
) {
    backend.toggle_tracks_in_playlist(playlist_index, track_indices);
}

#[tauri::command]
pub fn remove_sidebar_rows(backend: State<'_, AppBackend>, rows: Vec<usize>) {
    backend.remove_sidebar_rows(rows);
}

#[tauri::command]
pub fn move_sidebar_rows(
    backend: State<'_, AppBackend>,
    rows: Vec<usize>,
    insert_before: usize,
) -> Result<Option<Vec<usize>>, String> {
    backend.move_sidebar_rows(rows, insert_before)
}

#[tauri::command]
pub fn preview_thumb_settings(backend: State<'_, AppBackend>, thumb_size: f32, thumb_blur: f32) {
    backend.preview_thumb_settings(thumb_size, thumb_blur);
}

#[tauri::command]
pub fn revert_thumb_settings(backend: State<'_, AppBackend>, thumb_size: f32, thumb_blur: f32) {
    backend.revert_thumb_settings(thumb_size, thumb_blur);
}

#[tauri::command]
pub fn save_settings(
    backend: State<'_, AppBackend>,
    tray: State<'_, crate::tray::TrayState>,
    music_dir: String,
    thumb_size: f32,
    thumb_blur: f32,
    language: Option<String>,
    accent_color: Option<String>,
    discord_rpc: bool,
    discord_client_id: String,
) -> Result<ConfigDto, String> {
    let dto = backend.save_settings(
        music_dir,
        thumb_size,
        thumb_blur,
        language,
        accent_color,
        discord_rpc,
        discord_client_id,
    )?;
    tray.refresh();
    Ok(dto)
}

#[tauri::command]
pub fn apply_style_window_size(
    window: tauri::WebviewWindow,
    backend: State<'_, AppBackend>,
    style: String,
    default_width: f64,
    default_height: f64,
) -> Result<(), String> {
    let neo = style.eq_ignore_ascii_case("neo");
    backend.set_neo_style(neo);
    if !neo {
        return Ok(());
    }
    let saved = backend.saved_neo_window_size().ok().flatten();
    let (mut target_w, mut target_h) = match saved {
        Some((w, h)) => (w as f64, h as f64),
        None => (default_width, default_height),
    };
    if let Some(monitor) =
        window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten())
    {
        let scale = monitor.scale_factor().max(0.1);
        let work = monitor.work_area().size;
        let avail_w = work.width as f64 / scale;
        let avail_h = work.height as f64 / scale;
        if avail_w > 0.0 && avail_h > 0.0 {
            target_w = target_w.min(avail_w).max(640.0_f64.min(avail_w));
            target_h = target_h.min(avail_h).max(480.0_f64.min(avail_h));
        }
    }
    let _ = window.set_size(tauri::LogicalSize::new(target_w.round(), target_h.round()));
    if saved.is_none() {
        let _ = window.center();
    }
    Ok(())
}

#[tauri::command]
pub fn delete_database(backend: State<'_, AppBackend>) {
    backend.delete_database();
}

#[tauri::command]
pub async fn pick_music_folder() -> Option<String> {
    let lang = crate::i18n::active_lang();
    let picked = rfd::AsyncFileDialog::new()
        .set_title(crate::i18n::tr(lang, "settings_music_dir_placeholder"))
        .pick_folder()
        .await?;
    Some(picked.path().display().to_string())
}

#[tauri::command]
pub async fn pick_cover_image(
    backend: State<'_, AppBackend>,
) -> Result<Option<PickedCoverDto>, String> {
    let lang = crate::i18n::active_lang();
    let Some(picked) = rfd::AsyncFileDialog::new()
        .set_title(crate::i18n::tr(lang, "dialog_pick_cover"))
        .add_filter("Images", &["jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff", "webp"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let bytes = std::fs::read(picked.path())
        .map_err(|err| crate::i18n::tr_fmt(lang, "err_open_file", &[("err", &err.to_string())]))?;
    let preview_data_url = backend::encode_image_data_url(&bytes)
        .ok_or_else(|| crate::i18n::tr(lang, "err_read_image").to_string())?;
    let token = backend.stage_cover_bytes(bytes);
    Ok(Some(PickedCoverDto {
        token,
        preview_data_url,
    }))
}

#[tauri::command]
pub fn discard_staged_cover(backend: State<'_, AppBackend>, token: u64) {
    backend.discard_staged_cover(token);
}

#[tauri::command(async)]
pub fn read_track_metadata(
    backend: State<'_, AppBackend>,
    track_index: usize,
) -> Result<LoadedMetadataDto, String> {
    backend.read_track_metadata(track_index)
}

#[tauri::command(async)]
pub fn save_track_metadata(
    backend: State<'_, AppBackend>,
    track_index: usize,
    meta: TrackMetadataDto,
    cover_mode: String,
    cover_token: Option<u64>,
) -> Result<(), String> {
    backend.save_track_metadata(track_index, meta, &cover_mode, cover_token)
}
