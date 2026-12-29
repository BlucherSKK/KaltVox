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

//! Application icon rasterized from the embedded SVG asset.

use resvg::{tiny_skia, usvg};

pub const ICON_SVG: &[u8] = include_bytes!("../assets/kaltvox.svg");

/// Rasterizes the embedded SVG icon into straight (non-premultiplied) RGBA8 bytes.
pub fn render_rgba(size: u32) -> Option<(u32, u32, Vec<u8>)> {
    if size == 0 {
        return None;
    }
    let tree =
        usvg::Tree::from_data(ICON_SVG, &usvg::Options::default(), &usvg::Resolvers::default())
            .ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    let tree_size = tree.size();
    let sx = size as f32 / tree_size.width().max(1.0);
    let sy = size as f32 / tree_size.height().max(1.0);
    resvg::render(&tree, tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for px in pixmap.pixels() {
        let c = px.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Some((size, size, rgba))
}

/// Builds the window icon for `eframe::ViewportBuilder::with_icon`.
pub fn window_icon() -> Option<eframe::egui::IconData> {
    let (width, height, rgba) = render_rgba(128)?;
    Some(eframe::egui::IconData {
        rgba,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_icon_renders_transparent_background_and_opaque_raven() {
        let (w, h, rgba) = render_rgba(64).expect("icon SVG must rasterize");
        assert_eq!((w, h), (64, 64));
        assert_eq!(rgba.len(), 64 * 64 * 4);
        assert_eq!(rgba[3], 0, "top-left corner must be transparent");
        let opaque = rgba.chunks_exact(4).filter(|px| px[3] == 255).count();
        assert!(opaque > 200, "raven silhouette must be opaque, got {opaque}");
    }
}
