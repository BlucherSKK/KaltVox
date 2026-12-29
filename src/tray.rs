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

use std::sync::mpsc::Receiver;

use eframe::egui;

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
    use std::sync::mpsc::Sender;

    use eframe::egui;
    use ksni::blocking::TrayMethods;

    use super::TrayCommand;

    pub struct TrayHandle {
        handle: ksni::blocking::Handle<KaltVoxTray>,
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            self.handle.shutdown();
        }
    }

    struct KaltVoxTray {
        icons: Vec<ksni::Icon>,
        tx: Sender<TrayCommand>,
        ctx: egui::Context,
    }

    impl KaltVoxTray {
        fn send(&self, cmd: TrayCommand) {
            let _ = self.tx.send(cmd);
            self.ctx.request_repaint();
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
            vec![
                StandardItem {
                    label: "Show KaltVox".into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::ShowOrFocus)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "Play / Pause".into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::PlayPause)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Previous".into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::Prev)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Next".into(),
                    activate: Box::new(|this: &mut Self, _| this.send(TrayCommand::Next)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "Quit".into(),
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

    pub fn spawn(
        ctx: egui::Context,
    ) -> (Option<TrayHandle>, std::sync::mpsc::Receiver<TrayCommand>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let tray = KaltVoxTray {
            icons: build_icons(),
            tx,
            ctx,
        };
        let handle = tray.assume_sni_available(true).spawn().ok().map(|handle| TrayHandle {
            handle,
        });
        (handle, rx)
    }
}

#[cfg(target_os = "linux")]
pub use linux::TrayHandle;

#[cfg(not(target_os = "linux"))]
pub struct TrayHandle;

pub fn spawn(ctx: egui::Context) -> (Option<TrayHandle>, Receiver<TrayCommand>) {
    #[cfg(target_os = "linux")]
    {
        linux::spawn(ctx)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = ctx;
        let (_tx, rx) = std::sync::mpsc::channel();
        (None, rx)
    }
}
