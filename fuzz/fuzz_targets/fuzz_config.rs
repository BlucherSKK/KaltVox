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

#![no_main]

use kaltvox::config;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = config::parse_color(text);
        let _ = config::parse_len(text);
        if let Ok(cfg) = config::parse_overlay(text) {
            for block in &cfg.blocks {
                let _ = config::place(block, 1280.0, 760.0);
                let _ = config::resolve_edges(block, "padding", 1280.0, 760.0);
                let _ = config::resolve_edges(block, "margin", 1280.0, 760.0);
                let _ = config::visible(block);
                let _ = config::z_index(block);
            }
            let _ = cfg.to_xml();
        }
    }
});
