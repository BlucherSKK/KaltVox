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

//! Linux StatusNotifierItem system tray integration.

use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    ShowOrFocus,
    PlayPause,
    Prev,
    Next,
    Quit,
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::Arc;

    use ksni::blocking::TrayMethods;

    use super::TrayCommand;

    pub struct TrayHandle {
        handle: ksni::blocking::Handle<KaltVoxTray>,
    }

    impl TrayHandle {
        pub fn refresh(&self) {
            let _ = self.handle.update(|_| {});
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            self.handle.shutdown();
        }
    }

    struct KaltVoxTray {
        icons: Vec<ksni::Icon>,
        on_command: Arc<dyn Fn(TrayCommand) + Send + Sync>,
    }

    impl KaltVoxTray {
        fn send(&self, cmd: TrayCommand) {
            (self.on_command)(cmd);
        }
    }

    impl ksni::Tray for KaltVoxTray {
        fn id(&self) -> String {
            "kaltvox".into()
        }

        fn category(&self) -> ksni::Category {
            ksni::Category::ApplicationStatus
        }

        fn title(&self) -> String {
            "KaltVox".into()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.icons.clone()
        }

        fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
            self.send(TrayCommand::ShowOrFocus);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            let lang = crate::i18n::active_lang();
            vec![
                StandardItem {
                    label: crate::i18n::tr(lang, "tray_show").into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::ShowOrFocus)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: crate::i18n::tr(lang, "tray_play_pause").into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::PlayPause)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: crate::i18n::tr(lang, "tray_prev").into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::Prev)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: crate::i18n::tr(lang, "tray_next").into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::Next)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: crate::i18n::tr(lang, "tray_quit").into(),
                    icon_name: "application-exit".into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    fn build_icons() -> Vec<ksni::Icon> {
        let mut icons = Vec::new();
        for size in [64, 32] {
            if let Some((w, h, mut data)) = crate::icon::render_rgba(size) {
                for px in data.chunks_exact_mut(4) {
                    px.rotate_right(1);
                }
                icons.push(ksni::Icon {
                    width: w as i32,
                    height: h as i32,
                    data,
                });
            }
        }
        icons
    }

    pub fn spawn(on_command: Arc<dyn Fn(TrayCommand) + Send + Sync>) -> Option<TrayHandle> {
        let tray = KaltVoxTray {
            icons: build_icons(),
            on_command,
        };
        tray.assume_sni_available(true).spawn().ok().map(|handle| TrayHandle {
            handle,
        })
    }
}

#[cfg(target_os = "linux")]
pub use linux::TrayHandle;

#[cfg(not(target_os = "linux"))]
pub struct TrayHandle;

#[cfg(not(target_os = "linux"))]
impl TrayHandle {
    pub fn refresh(&self) {}
}

pub struct TrayState(std::sync::Mutex<Option<TrayHandle>>);

impl TrayState {
    pub fn new(handle: Option<TrayHandle>) -> Self {
        Self(std::sync::Mutex::new(handle))
    }

    pub fn refresh(&self) {
        if let Ok(guard) = self.0.lock() {
            if let Some(handle) = guard.as_ref() {
                handle.refresh();
            }
        }
    }
}

pub fn spawn(on_command: Arc<dyn Fn(TrayCommand) + Send + Sync>) -> Option<TrayHandle> {
    #[cfg(target_os = "linux")]
    {
        linux::spawn(on_command)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = on_command;
        None
    }
}
