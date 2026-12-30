// Copyright (C) 2026 BlucherSKK <rus.bondarenko2007@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Native window chrome declared by a UI bundle.
//!
//! A theme keeps the values in its JavaScript and Rust only interprets them.
//! Put one assignment anywhere in the bundle (it must survive minification):
//!
//! ```js
//! globalThis.__KV_WINDOW__ = "@kv.window radius:12px; border:1px solid #4a4a4a";
//! ```
//!
//! Rust reads `@kv.window` at launch and publishes
//! `--kv-window-radius`, `--kv-window-border-width`, and
//! `--kv-window-border-color` for the theme CSS. A radius above zero also
//! asks the native window for transparent corners.

#[derive(Debug, Clone, PartialEq)]
pub struct WindowChrome {
    pub radius_px: f64,
    pub border_width_px: f64,
    pub border_color: String,
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self {
            radius_px: 0.0,
            border_width_px: 0.0,
            border_color: "transparent".to_string(),
        }
    }
}

impl WindowChrome {
    pub fn wants_transparent_corners(&self) -> bool {
        self.radius_px > 0.0
    }

    /// Script that runs before the theme so CSS can use the parsed values.
    pub fn init_script(&self) -> String {
        let radius = css_px(self.radius_px);
        let width = css_px(self.border_width_px);
        let color = serde_json::to_string(&self.border_color)
            .unwrap_or_else(|_| "\"transparent\"".to_string());
        format!(
            "document.documentElement.style.setProperty(\"--kv-window-radius\",{radius});\
document.documentElement.style.setProperty(\"--kv-window-border-width\",{width});\
document.documentElement.style.setProperty(\"--kv-window-border-color\",{color});"
        )
    }
}

pub fn parse_ui_js(js: &str) -> WindowChrome {
    let Some(at) = js.find("@kv.window") else {
        return WindowChrome::default();
    };
    let body = js[at + "@kv.window".len()..]
        .trim_start()
        .split(['\n', '\r', '"', '\''])
        .next()
        .unwrap_or("");
    let mut chrome = WindowChrome::default();
    for directive in body.split(';') {
        let directive = directive.trim().trim_end_matches("*/").trim();
        let Some((key, value)) = directive.split_once(':') else {
            continue;
        };
        match key.trim() {
            "radius" => {
                if let Some(px) = parse_px(value.trim()) {
                    chrome.radius_px = px.clamp(0.0, 64.0);
                }
            }
            "border" => {
                let (width, color) = parse_border(value.trim());
                chrome.border_width_px = width.clamp(0.0, 8.0);
                chrome.border_color = color;
            }
            _ => {}
        }
    }
    chrome
}

fn css_px(value: f64) -> String {
    serde_json::to_string(&format!("{value}px")).unwrap_or_else(|_| "\"0px\"".to_string())
}

fn parse_px(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("none") {
        return Some(0.0);
    }
    let number = raw.strip_suffix("px").unwrap_or(raw).trim();
    let value = number.parse::<f64>().ok()?;
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

fn parse_border(value: &str) -> (f64, String) {
    if value.is_empty() || value.eq_ignore_ascii_case("none") {
        return (0.0, "transparent".to_string());
    }
    let mut parts = value.split_whitespace();
    let Some(width_tok) = parts.next() else {
        return (0.0, "transparent".to_string());
    };
    let width = parse_px(width_tok).unwrap_or(0.0);
    let rest: Vec<&str> = parts.collect();
    let color_parts = if rest.first().is_some_and(|style| {
        matches!(*style, "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge")
    }) {
        &rest[1..]
    } else {
        rest.as_slice()
    };
    let color = color_parts.join(" ");
    if color.is_empty() {
        (width, "transparent".to_string())
    } else {
        (width, color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_macro_is_a_square_window() {
        let chrome = parse_ui_js("console.log('theme')");
        assert!(!chrome.wants_transparent_corners());
        assert_eq!(chrome.border_width_px, 0.0);
    }

    #[test]
    fn reads_radius_and_gray_border_from_the_js_string() {
        let js =
            r#"globalThis.__KV_WINDOW__ = "@kv.window radius:12px; border:1px solid #4a4a4a";"#;
        let chrome = parse_ui_js(js);
        assert_eq!(chrome.radius_px, 12.0);
        assert_eq!(chrome.border_width_px, 1.0);
        assert_eq!(chrome.border_color, "#4a4a4a");
        assert!(chrome.wants_transparent_corners());
        let script = chrome.init_script();
        assert!(script.contains("\"12px\""));
        assert!(script.contains("\"#4a4a4a\""));
    }

    #[test]
    fn border_none_and_clamped_radius() {
        let chrome = parse_ui_js("@kv.window radius: 400px; border: none");
        assert_eq!(chrome.radius_px, 64.0);
        assert_eq!(chrome.border_width_px, 0.0);
        assert_eq!(chrome.border_color, "transparent");
    }
}
