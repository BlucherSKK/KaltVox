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

//! KaltVox Tauri desktop shell. Loads UI JS from disk (`ui/dist/ui.js` in `testui`
//! mode, or alongside `config.xml` for clients).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use tauri::http::{Response, StatusCode, header};
use tauri::webview::Color;
use tauri::{Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use kaltvox::backend::{self, AppBackend, CoverFetch};
use kaltvox::tray::{self, TrayCommand, TrayState};
use kaltvox::{commands, config, icon};

#[cfg(target_os = "windows")]
const PROTOCOL_BASE: &str = "http://kaltvox.localhost";
#[cfg(not(target_os = "windows"))]
const PROTOCOL_BASE: &str = "kaltvox://localhost";

#[cfg(target_os = "linux")]
mod linux_window {
    use gtk::prelude::*;
    use tauri::WebviewWindow;
    use webkit2gtk::WebViewExt;

    fn punch_alpha(widget: &gtk::Widget) {
        if let Some(gdk_window) = widget.window() {
            // NULL means "fully opaque". An empty region tells the compositor
            // the buffer has alpha, so CSS-rounded corners can show the desktop.
            let empty = gtk::cairo::Region::create();
            gdk_window.set_opaque_region(Some(&empty));
        }
        if let Some(view) = widget.downcast_ref::<webkit2gtk::WebView>() {
            view.set_background_color(&gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 0.0));
        }
        if let Some(container) = widget.downcast_ref::<gtk::Container>() {
            for child in container.children() {
                punch_alpha(&child);
            }
        }
    }

    pub fn allow_transparent_corners(window: &WebviewWindow) {
        let Ok(gtk_window) = window.gtk_window() else {
            return;
        };
        gtk_window.set_app_paintable(true);
        if let Some(screen) = GtkWindowExt::screen(&gtk_window) {
            if let Some(visual) = screen.rgba_visual() {
                gtk_window.set_visual(Some(&visual));
            }
            let provider = gtk::CssProvider::new();
            if provider
                .load_from_data(b"window, webkitwebview { background-color: transparent; }")
                .is_ok()
            {
                gtk::StyleContext::add_provider_for_screen(
                    &screen,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
        }
        let root = gtk_window.clone();
        gtk_window.connect_realize(move |win| punch_alpha(win.upcast_ref()));
        gtk_window.connect_size_allocate(move |win, _| punch_alpha(win.upcast_ref()));
        if root.window().is_some() {
            punch_alpha(root.upcast_ref());
        }
    }
}

fn logical_window_size(window: &WebviewWindow) -> Option<(f32, f32)> {
    if window.is_maximized().unwrap_or(false) {
        return None;
    }
    let size = window.inner_size().ok()?;
    let scale = window.scale_factor().unwrap_or(1.0).max(0.1);
    Some(((size.width as f64 / scale) as f32, (size.height as f64 / scale) as f32))
}

fn parse_track_index(query: Option<&str>) -> Option<usize> {
    let query = query?;
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("i=") {
            return val.parse::<usize>().ok();
        }
    }
    None
}

fn js_error_payload(msg: &str) -> Vec<u8> {
    let escaped = serde_json::to_string(msg).unwrap_or_else(|_| "\"UI load error\"".to_string());
    format!(
        "(function(){{var r=document.getElementById('app');if(r){{var d=document.createElement('div');d.className='kv-boot-error';var h=document.createElement('h1');h.textContent='KaltVox UI failed to load';var p=document.createElement('pre');p.textContent={escaped};d.appendChild(h);d.appendChild(p);r.innerHTML='';r.appendChild(d);}}}})();"
    )
    .into_bytes()
}

fn main() {
    let config = config::Config::load();
    kaltvox::i18n::set_active_lang(config.language.as_deref());
    let _ = config::ensure_ui_js();

    let bg_color = config
        .block("window")
        .and_then(|b| config::color(b, "background"))
        .map(|[r, g, b, a]| Color(r, g, b, a))
        .unwrap_or(Color(0x1e, 0x1a, 0x16, 0xff));
    let window_chrome =
        kaltvox::window_chrome::parse_ui_js(&config::load_ui_js().unwrap_or_default());
    let transparent_corners = window_chrome.wants_transparent_corners();

    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("kaltvox", |ctx, request, responder| {
            let path = request.uri().path().to_string();
            let query = request.uri().query().map(ToOwned::to_owned);
            let app_handle = ctx.app_handle().clone();

            tauri::async_runtime::spawn_blocking(move || {
                let response = match path.as_str() {
                    "/ui.js" => match config::load_ui_js() {
                        Ok(js) => Response::builder()
                            .status(StatusCode::OK)
                            .header(header::CONTENT_TYPE, "application/javascript; charset=utf-8")
                            .header(header::CACHE_CONTROL, "no-store")
                            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .body(js.into_bytes())
                            .unwrap(),
                        Err(err) => Response::builder()
                            .status(StatusCode::OK)
                            .header(header::CONTENT_TYPE, "application/javascript; charset=utf-8")
                            .header(header::CACHE_CONTROL, "no-store")
                            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .body(js_error_payload(&err))
                            .unwrap(),
                    },
                    "/cover" => {
                        let fetched = parse_track_index(query.as_deref())
                            .map(|idx| {
                                app_handle.state::<AppBackend>().cover_by_track_index(idx)
                            })
                            .unwrap_or(CoverFetch::Missing);
                        match fetched {
                            CoverFetch::Ready(bytes) => Response::builder()
                                .status(StatusCode::OK)
                                .header(header::CONTENT_TYPE, "image/jpeg")
                                .header(header::CACHE_CONTROL, "max-age=3600")
                                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                .body(bytes.to_vec())
                                .unwrap(),
                            CoverFetch::Missing => Response::builder()
                                .status(StatusCode::NOT_FOUND)
                                .header(header::CACHE_CONTROL, "max-age=3600")
                                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                .body(Vec::new())
                                .unwrap(),
                            CoverFetch::Pending => Response::builder()
                                .status(StatusCode::NOT_FOUND)
                                .header(header::CACHE_CONTROL, "no-store")
                                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                .body(Vec::new())
                                .unwrap(),
                        }
                    }
                    _ => Response::builder()
                        .status(StatusCode::NOT_FOUND)
                        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                        .body(Vec::new())
                        .unwrap(),
                };
                responder.respond(response);
            });
        })
        .setup(move |app| {
            let app_handle = app.handle().clone();
            let backend = AppBackend::start(app_handle.clone(), config.clone());
            app.manage(backend);

            let tray_app = app_handle.clone();
            let tray_handle = tray::spawn(Arc::new(move |cmd| {
                let backend = tray_app.state::<AppBackend>();
                match cmd {
                    TrayCommand::ShowOrFocus => {
                        if let Some(win) = tray_app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    TrayCommand::PlayPause => backend.toggle_play(),
                    TrayCommand::Prev => backend.prev_track(),
                    TrayCommand::Next => backend.next_track(),
                    TrayCommand::Quit => {
                        let size = tray_app
                            .get_webview_window("main")
                            .as_ref()
                            .and_then(logical_window_size);
                        backend.save_sync(size.map(|s| s.0), size.map(|s| s.1));
                        tray_app.exit(0);
                    }
                }
            }));
            app.manage(TrayState::new(tray_handle));

            let initial_config_json = serde_json::to_string(&backend::config_to_dto(&config))
                .unwrap_or_else(|_| "null".to_string());
            let mut builder = WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::App("index.html".into()),
            )
            .title("KaltVox")
            .inner_size(config.window_width as f64, config.window_height as f64)
            .min_inner_size(960.0, 640.0)
            .decorations(false)
            .resizable(true)
            .visible(false)
            .transparent(transparent_corners)
            .shadow(false)
            .background_color(if transparent_corners {
                Color(0, 0, 0, 0)
            } else {
                bg_color
            })
            .initialization_script(format!(
                "window.__KALTVOX_ORIGIN__ = {PROTOCOL_BASE:?};\nwindow.__KALTVOX_INITIAL_CONFIG__ = {initial_config_json};\n{}",
                window_chrome.init_script()
            ));

            if let Some(win_icon) = icon::tauri_window_icon() {
                builder = builder.icon(win_icon)?;
            }

            let window = builder.build()?;
            #[cfg(target_os = "linux")]
            if transparent_corners {
                linux_window::allow_transparent_corners(&window);
            }
            let win_for_events = window.clone();
            let event_app = app_handle.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Resized(_) => {
                    if win_for_events.is_visible().unwrap_or(false) {
                        if let Some((w, h)) = logical_window_size(&win_for_events) {
                            event_app.state::<AppBackend>().remember_window(w, h);
                        }
                    }
                }
                WindowEvent::CloseRequested { .. } => {
                    let size = logical_window_size(&win_for_events);
                    event_app
                        .state::<AppBackend>()
                        .save_sync(size.map(|s| s.0), size.map(|s| s.1));
                }
                _ => {}
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::get_library,
            commands::get_config,
            commands::get_visualizer_levels,
            commands::toggle_play,
            commands::next_track,
            commands::prev_track,
            commands::seek_frac,
            commands::play_row,
            commands::play_library_track,
            commands::play_indices,
            commands::play_playlist,
            commands::preview_volume,
            commands::commit_volume,
            commands::select_playlist,
            commands::create_playlist,
            commands::delete_playlist,
            commands::add_playing,
            commands::toggle_tracks_in_playlist,
            commands::remove_sidebar_rows,
            commands::move_sidebar_rows,
            commands::preview_thumb_settings,
            commands::revert_thumb_settings,
            commands::save_settings,
            commands::apply_style_window_size,
            commands::delete_database,
            commands::pick_music_folder,
            commands::pick_cover_image,
            commands::discard_staged_cover,
            commands::read_track_metadata,
            commands::save_track_metadata,
        ])
        .run(tauri::generate_context!())
        .expect("error while running KaltVox");
}
