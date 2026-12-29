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

//! KaltVox window. Layout and colors come from the XML config.

use eframe::egui;
use kaltvox::{config, icon, ui};

fn main() -> eframe::Result {
    let config = config::Config::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("kaltvox")
        .with_title("KaltVox")
        .with_inner_size([config.window_width, config.window_height])
        .with_min_inner_size([960.0, 640.0])
        .with_decorations(false)
        .with_resizable(true);
    if let Some(app_icon) = icon::window_icon() {
        viewport = viewport.with_icon(app_icon);
    }
    eframe::run_native(
        "KaltVox",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::KaltVoxApp::new(cc, config)))),
    )
}
