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

use kaltvox::audio::{self, Viz};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() < 4 {
        return;
    }
    let viz = Viz::new();
    let sample_rate = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    viz.reset(sample_rate);
    for chunk in data[4..].chunks_exact(4) {
        let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        viz.push_sample(sample);
    }
    let levels = viz.levels();
    for (idx, level) in levels.iter().enumerate() {
        assert!(level.is_finite(), "band {idx} level is not finite: {level}");
        assert!((0.0..=1.0).contains(level), "band {idx} level out of range: {level}");
        let freq = audio::band_center_hz(idx);
        assert!(freq.is_finite() && freq > 0.0);
    }
    viz.clear();
});
