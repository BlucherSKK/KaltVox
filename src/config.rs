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

//! UI layout and session in one XML file.
//!
//! `cargo run --features testui` reads `example/config.xml` in the repo.
//! A normal build reads `~/.config/kaltvox/config.xml` on Unix or `%APPDATA%\kaltvox\config.xml` on Windows.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_XML: &str = include_str!("default_config.xml");
pub const DEFAULT_UI_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/default_ui.js"));

const PROP_ORDER: &[&str] = &[
    "title",
    "visible",
    "zIndex",
    "left",
    "top",
    "right",
    "bottom",
    "width",
    "height",
    "margin",
    "padding",
    "border",
    "borderColor",
    "background",
    "color",
    "accent",
    "fontSize",
    "opacity",
    "headerHeight",
    "headerBackground",
    "headerColor",
];

const DRAW_ORDER: &[&str] = &[
    "window",
    "titleBar",
    "playlistDok",
    "trackTabs",
    "tracksDok",
    "nowPlaying",
    "visualizer",
    "transport",
    "settings",
];

#[derive(Clone, Debug)]
pub struct Block {
    pub name: String,
    pub props: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub music_dir: Option<PathBuf>,
    pub volume: f32,
    pub last_playlist: Option<String>,
    pub language: Option<String>,
    pub accent_color: Option<String>,
    pub window_width: f32,
    pub window_height: f32,
    pub neo_window_width: Option<f32>,
    pub neo_window_height: Option<f32>,
    pub thumb_size: f32,
    pub thumb_blur: f32,
    pub discord_rpc: bool,
    pub discord_client_id: String,
    pub blocks: Vec<Block>,
    pub path: PathBuf,
    pub load_error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Auto,
    Px(f32),
    Percent(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn database_path() -> PathBuf {
    if cfg!(feature = "testui") {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("example").join("library.redb")
    } else {
        config_path()
            .parent()
            .map(|dir| dir.join("library.redb"))
            .unwrap_or_else(|| PathBuf::from("library.redb"))
    }
}

pub fn config_path() -> PathBuf {
    if cfg!(feature = "testui") {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("example").join("config.xml")
    } else {
        #[cfg(windows)]
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        #[cfg(windows)]
        {
            PathBuf::from(base).join("kaltvox").join("config.xml")
        }
        #[cfg(not(windows))]
        {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".config").join("kaltvox").join("config.xml")
        }
    }
}

pub fn ui_js_path() -> PathBuf {
    if cfg!(feature = "testui") {
        if let Ok(raw) = std::env::var("KALTVOX_UI_JS") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui").join("dist").join("ui.js")
    } else {
        config_path()
            .parent()
            .map(|dir| dir.join("ui.js"))
            .unwrap_or_else(|| PathBuf::from("ui.js"))
    }
}

pub fn ensure_ui_js() -> Result<PathBuf, String> {
    let path = ui_js_path();
    if cfg!(feature = "testui") {
        return Ok(path);
    }
    if !path.exists() && !DEFAULT_UI_JS.is_empty() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&path, DEFAULT_UI_JS)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(path)
}

pub fn load_ui_js() -> Result<String, String> {
    let path = ui_js_path();
    match fs::read_to_string(&path) {
        Ok(js) => Ok(js),
        Err(error) if cfg!(feature = "testui") => Err(format!(
            "cannot read {}: {error}. Run ./scripts/build-ui.sh or ./run.sh first.",
            path.display()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if DEFAULT_UI_JS.is_empty() {
                return Err(format!("cannot read {}: {error}", path.display()));
            }
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            }
            fs::write(&path, DEFAULT_UI_JS)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            Ok(DEFAULT_UI_JS.to_string())
        }
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(text) => match parse_overlay(&text) {
                Ok(mut cfg) => {
                    cfg.path = path;
                    cfg
                }
                Err(error) => broken(path.clone(), error),
            },
            Err(error) => {
                let mut cfg = match parse_overlay(DEFAULT_XML) {
                    Ok(cfg) => cfg,
                    Err(error) => broken(path.clone(), error),
                };
                cfg.path = path;
                if cfg!(feature = "testui") {
                    cfg.load_error = Some(format!("cannot read {}: {error}", cfg.path.display()));
                } else if let Err(error) = cfg.save() {
                    cfg.load_error = Some(error);
                }
                cfg
            }
        }
    }

    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.name == name)
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(format!("config was not loaded ({error})"));
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&self.path, self.to_xml())
            .map_err(|e| format!("cannot write {}: {e}", self.path.display()))
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!--\n\
             \x20\x20Блоки: window, titleBar, playlistDok, tracksDok, nowPlaying, visualizer, transport, settings.\n\
             \x20\x20Положение и стиль — дочерние элементы, по смыслу как CSS.\n\
             \x20\x20Длины: 12, 12px или 30%. Якоря: left, top, right, bottom, width, height.\n\
             \x20\x20Также: margin, padding, border, borderColor, background, color, accent, fontSize, opacity,\n\
             \x20\x20headerHeight, headerBackground, headerColor, visible, zIndex, title.\n\
             \x20\x20padding и margin: одно число или до четырёх через пробел (верх, право, низ, лево).\n\
             \x20\x20Имена с дефисом тоже читаются: border-color, font-size, background-color, z-index.\n\
             -->\n\
             <kaltvox>\n\
             \x20 <session>\n",
        );
        push_text(
            &mut out,
            "musicDir",
            self.music_dir.as_deref().map(Path::to_string_lossy).as_deref().unwrap_or(""),
            2,
        );
        push_text(&mut out, "volume", &fmt_num(self.volume), 2);
        push_text(&mut out, "lastPlaylist", self.last_playlist.as_deref().unwrap_or(""), 2);
        push_text(&mut out, "language", self.language.as_deref().unwrap_or(""), 2);
        push_text(&mut out, "accentColor", self.accent_color.as_deref().unwrap_or(""), 2);
        push_text(&mut out, "windowWidth", &fmt_num(self.window_width), 2);
        push_text(&mut out, "windowHeight", &fmt_num(self.window_height), 2);
        if let Some(w) = self.neo_window_width {
            push_text(&mut out, "neoWindowWidth", &fmt_num(w), 2);
        }
        if let Some(h) = self.neo_window_height {
            push_text(&mut out, "neoWindowHeight", &fmt_num(h), 2);
        }
        push_text(&mut out, "thumbSize", &fmt_num(self.thumb_size), 2);
        push_text(&mut out, "thumbBlur", &fmt_num(self.thumb_blur), 2);
        push_text(
            &mut out,
            "discordRpc",
            if self.discord_rpc {
                "true"
            } else {
                "false"
            },
            2,
        );
        push_text(&mut out, "discordClientId", &self.discord_client_id, 2);
        out.push_str("  </session>\n");
        let mut blocks = self.blocks.clone();
        blocks.sort_by_key(|block| draw_rank(&block.name));
        for block in blocks {
            out.push_str(&format!("  <{}>\n", block.name));
            let mut seen = BTreeMap::<&str, ()>::new();
            for key in PROP_ORDER {
                if let Some(value) = block.props.get(*key) {
                    push_text(&mut out, key, value, 2);
                    seen.insert(key, ());
                }
            }
            for (key, value) in &block.props {
                if seen.contains_key(key.as_str()) {
                    continue;
                }
                push_text(&mut out, key, value, 2);
            }
            out.push_str(&format!("  </{}>\n", block.name));
        }
        out.push_str("</kaltvox>\n");
        out
    }
}

pub fn normalize_accent_color(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("default")
        || trimmed.eq_ignore_ascii_case("auto")
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "green" | "orange" | "blue" | "purple" | "rose" | "cyan" | "gold" => return Some(lower),
        _ => {}
    }
    if lower.len() == 7
        && lower.starts_with('#')
        && lower.as_bytes()[1..].iter().all(|b| b.is_ascii_hexdigit())
    {
        return Some(lower);
    }
    None
}

fn broken(path: PathBuf, error: String) -> Config {
    Config {
        music_dir: None,
        volume: 0.8,
        last_playlist: None,
        language: None,
        accent_color: None,
        window_width: 1280.0,
        window_height: 760.0,
        neo_window_width: None,
        neo_window_height: None,
        thumb_size: 36.0,
        thumb_blur: 0.5,
        discord_rpc: false,
        discord_client_id: String::new(),
        blocks: Vec::new(),
        path,
        load_error: Some(error),
    }
}

fn draw_rank(name: &str) -> (usize, String) {
    DRAW_ORDER
        .iter()
        .position(|item| *item == name)
        .map(|index| (index, String::new()))
        .unwrap_or((DRAW_ORDER.len(), name.to_string()))
}

fn push_text(out: &mut String, key: &str, value: &str, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
    out.push('<');
    out.push_str(key);
    out.push('>');
    out.push_str(&escape(value));
    out.push_str("</");
    out.push_str(key);
    out.push_str(">\n");
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fmt_num(value: f32) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    if (rounded - rounded.round()).abs() < 0.001 {
        format!("{}", rounded.round() as i32)
    } else {
        let text = format!("{rounded:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn parse_overlay(text: &str) -> Result<Config, String> {
    let mut cfg = parse_document(DEFAULT_XML)?;
    apply_tree(&mut cfg, text)?;
    Ok(cfg)
}

fn parse_document(text: &str) -> Result<Config, String> {
    let mut cfg = Config {
        music_dir: None,
        volume: 0.8,
        last_playlist: None,
        language: None,
        accent_color: None,
        window_width: 1280.0,
        window_height: 760.0,
        neo_window_width: None,
        neo_window_height: None,
        thumb_size: 36.0,
        thumb_blur: 0.5,
        discord_rpc: false,
        discord_client_id: String::new(),
        blocks: Vec::new(),
        path: PathBuf::new(),
        load_error: None,
    };
    apply_tree(&mut cfg, text)?;
    Ok(cfg)
}

fn apply_tree(cfg: &mut Config, text: &str) -> Result<(), String> {
    let doc = roxmltree::Document::parse(text).map_err(|e| format!("xml: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "kaltvox" {
        return Err(format!("root element is <{}>, expected <kaltvox>", root.tag_name().name()));
    }
    for node in root.children().filter(|node| node.is_element()) {
        let name = node.tag_name().name();
        if name == "session" {
            for field in node.children().filter(|child| child.is_element()) {
                let key = field.tag_name().name();
                let value = field.text().unwrap_or("").trim();
                match key {
                    "musicDir" => {
                        cfg.music_dir = if value.is_empty() {
                            None
                        } else {
                            Some(PathBuf::from(value))
                        };
                    }
                    "volume" => {
                        if let Ok(volume) = value.parse::<f32>() {
                            cfg.volume = volume.clamp(0.0, 1.0);
                        }
                    }
                    "lastPlaylist" => {
                        cfg.last_playlist = if value.is_empty() {
                            None
                        } else {
                            Some(value.to_string())
                        };
                    }
                    "language" => {
                        cfg.language = if value.is_empty() || value.eq_ignore_ascii_case("auto") {
                            None
                        } else {
                            Some(value.to_string())
                        };
                    }
                    "accentColor" => {
                        cfg.accent_color = normalize_accent_color(value);
                    }
                    "windowWidth" => {
                        if let Ok(width) = value.parse::<f32>() {
                            cfg.window_width = width.clamp(640.0, 8000.0);
                        }
                    }
                    "windowHeight" => {
                        if let Ok(height) = value.parse::<f32>() {
                            cfg.window_height = height.clamp(480.0, 8000.0);
                        }
                    }
                    "neoWindowWidth" => {
                        if let Ok(width) = value.parse::<f32>() {
                            cfg.neo_window_width = Some(width.clamp(640.0, 8000.0));
                        }
                    }
                    "neoWindowHeight" => {
                        if let Ok(height) = value.parse::<f32>() {
                            cfg.neo_window_height = Some(height.clamp(480.0, 8000.0));
                        }
                    }
                    "thumbSize" => {
                        if let Ok(size) = value.parse::<f32>() {
                            cfg.thumb_size = size.clamp(20.0, 96.0);
                        }
                    }
                    "thumbBlur" => {
                        if let Ok(blur) = value.parse::<f32>() {
                            cfg.thumb_blur = blur.clamp(0.0, 8.0);
                        }
                    }
                    "discordRpc" => {
                        cfg.discord_rpc = matches!(
                            value.to_ascii_lowercase().as_str(),
                            "1" | "true" | "yes" | "on"
                        );
                    }
                    "discordClientId" => {
                        let digits: String =
                            value.chars().filter(|ch| ch.is_ascii_digit()).collect();
                        cfg.discord_client_id = if (17..=20).contains(&digits.len()) {
                            digits
                        } else {
                            String::new()
                        };
                    }
                    _ => {}
                }
            }
            continue;
        }
        let mut props = BTreeMap::new();
        for prop in node.children().filter(|child| child.is_element()) {
            let key = canonical(prop.tag_name().name());
            let value = prop.text().unwrap_or("").trim().to_string();
            props.insert(key, value);
        }
        if let Some(existing) = cfg.blocks.iter_mut().find(|block| block.name == name) {
            for (key, value) in props {
                existing.props.insert(key, value);
            }
        } else {
            cfg.blocks.push(Block {
                name: name.to_string(),
                props,
            });
        }
    }
    Ok(())
}

fn canonical(name: &str) -> String {
    match name {
        "border-color" | "border_color" => "borderColor".to_string(),
        "background-color" | "backgroundColor" => "background".to_string(),
        "font-size" | "font_size" => "fontSize".to_string(),
        "header-height" | "header_height" => "headerHeight".to_string(),
        "header-background" | "header_background" => "headerBackground".to_string(),
        "header-color" | "header_color" => "headerColor".to_string(),
        "z-index" | "z_index" => "zIndex".to_string(),
        other => other.to_string(),
    }
}

pub fn len_of(block: &Block, key: &str) -> Len {
    block.props.get(key).map(|raw| parse_len(raw)).unwrap_or(Len::Auto)
}

pub fn parse_len(raw: &str) -> Len {
    let raw = raw.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
        return Len::Auto;
    }
    if let Some(num) = raw.strip_suffix('%') {
        return match num.trim().parse::<f32>() {
            Ok(value) => Len::Percent(value),
            Err(_) => Len::Auto,
        };
    }
    let num = raw.strip_suffix("px").unwrap_or(raw).trim();
    match num.parse::<f32>() {
        Ok(value) => Len::Px(value),
        Err(_) => Len::Auto,
    }
}

pub fn place(block: &Block, parent_w: f32, parent_h: f32) -> Placed {
    let margin = resolve_edges(block, "margin", parent_w, parent_h);
    let bound_w = (parent_w - margin[3] - margin[1]).max(0.0);
    let bound_h = (parent_h - margin[0] - margin[2]).max(0.0);
    let (x, w) =
        axis(len_of(block, "left"), len_of(block, "right"), len_of(block, "width"), bound_w);
    let (y, h) =
        axis(len_of(block, "top"), len_of(block, "bottom"), len_of(block, "height"), bound_h);
    Placed {
        x: margin[3] + x,
        y: margin[0] + y,
        w,
        h,
    }
}

fn axis(start: Len, end: Len, size: Len, bound: f32) -> (f32, f32) {
    let px = |len: Len| match len {
        Len::Auto => None,
        Len::Px(value) => Some(value),
        Len::Percent(value) => Some(bound * value / 100.0),
    };
    match (px(start), px(end), px(size)) {
        (Some(start), Some(end), None) => (start, (bound - start - end).max(0.0)),
        (Some(start), _, Some(size)) => (start, size.max(0.0)),
        (None, Some(end), Some(size)) => ((bound - end - size).max(0.0), size.max(0.0)),
        (Some(start), None, None) => (start, (bound - start).max(0.0)),
        (None, Some(end), None) => (0.0, (bound - end).max(0.0)),
        (None, None, Some(size)) => (0.0, size.max(0.0)),
        (None, None, None) => (0.0, bound),
    }
}

/// Top, right, bottom, left. A percentage is relative to the parent width, as in CSS.
pub fn resolve_edges(block: &Block, key: &str, parent_w: f32, parent_h: f32) -> [f32; 4] {
    let raw = block.props.get(key).map(String::as_str).unwrap_or("0");
    let parts: Vec<Len> = raw.split_whitespace().map(parse_len).collect();
    let px = |len: Len, _axis_size: f32| match len {
        Len::Px(value) => value,
        Len::Percent(value) => parent_w * value / 100.0,
        Len::Auto => 0.0,
    };
    let _ = parent_h;
    match parts.as_slice() {
        [] => [0.0; 4],
        [all] => {
            let v = px(*all, parent_w);
            [v, v, v, v]
        }
        [tb, lr] => {
            let v = px(*tb, parent_w);
            let h = px(*lr, parent_w);
            [v, h, v, h]
        }
        [top, lr, bottom] => {
            let h = px(*lr, parent_w);
            [px(*top, parent_w), h, px(*bottom, parent_w), h]
        }
        [top, right, bottom, left, ..] => {
            [px(*top, parent_w), px(*right, parent_w), px(*bottom, parent_w), px(*left, parent_w)]
        }
    }
}

pub fn number(block: &Block, key: &str, fallback: f32) -> f32 {
    block.props.get(key).and_then(|value| value.trim().parse::<f32>().ok()).unwrap_or(fallback)
}

pub fn z_index(block: &Block) -> i32 {
    block.props.get("zIndex").and_then(|value| value.trim().parse().ok()).unwrap_or(0)
}

pub fn visible(block: &Block) -> bool {
    match block.props.get("visible").map(|value| value.trim().to_ascii_lowercase()).as_deref() {
        None => true,
        Some("0" | "false" | "no" | "off" | "hidden" | "none") => false,
        Some(_) => true,
    }
}

pub fn text<'a>(block: &'a Block, key: &str) -> &'a str {
    block.props.get(key).map(|value| value.trim()).unwrap_or("")
}

pub fn color(block: &Block, key: &str) -> Option<[u8; 4]> {
    block.props.get(key).and_then(|value| parse_color(value))
}

pub fn parse_color(raw: &str) -> Option<[u8; 4]> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("transparent") {
        return Some([0, 0, 0, 0]);
    }
    if let Some(hex) = raw.strip_prefix('#') {
        return parse_hex(hex);
    }
    let lower = raw.to_ascii_lowercase();
    if let Some(body) = lower.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')) {
        let nums: Vec<&str> = body.split(',').map(str::trim).collect();
        if nums.len() == 4 {
            return Some([
                parse_channel(nums[0])?,
                parse_channel(nums[1])?,
                parse_channel(nums[2])?,
                parse_alpha(nums[3])?,
            ]);
        }
    }
    if let Some(body) = lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let nums: Vec<&str> = body.split(',').map(str::trim).collect();
        if nums.len() == 3 {
            return Some([
                parse_channel(nums[0])?,
                parse_channel(nums[1])?,
                parse_channel(nums[2])?,
                255,
            ]);
        }
    }
    None
}

fn parse_hex(hex: &str) -> Option<[u8; 4]> {
    let hex = hex.trim();
    match hex.len() {
        3 | 4 => {
            let mut chars = hex.chars();
            let r = expand(chars.next()?)?;
            let g = expand(chars.next()?)?;
            let b = expand(chars.next()?)?;
            let a = match chars.next() {
                Some(ch) => expand(ch)?,
                None => 255,
            };
            Some([r, g, b, a])
        }
        6 | 8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = if hex.len() == 8 {
                u8::from_str_radix(&hex[6..8], 16).ok()?
            } else {
                255
            };
            Some([r, g, b, a])
        }
        _ => None,
    }
}

fn expand(ch: char) -> Option<u8> {
    let digit = ch.to_digit(16)?;
    Some((digit * 17) as u8)
}

fn parse_channel(raw: &str) -> Option<u8> {
    let raw = raw.trim();
    if let Some(percent) = raw.strip_suffix('%') {
        let value = percent.trim().parse::<f32>().ok()?;
        return Some((value / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8);
    }
    let value = raw.parse::<f32>().ok()?;
    Some(value.round().clamp(0.0, 255.0) as u8)
}

fn parse_alpha(raw: &str) -> Option<u8> {
    let raw = raw.trim();
    if let Some(percent) = raw.strip_suffix('%') {
        let value = percent.trim().parse::<f32>().ok()?;
        return Some((value / 100.0 * 255.0).round().clamp(0.0, 255.0) as u8);
    }
    let value = raw.parse::<f32>().ok()?;
    if value <= 1.0 {
        Some((value * 255.0).round().clamp(0.0, 255.0) as u8)
    } else {
        Some(value.round().clamp(0.0, 255.0) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_xml_overrides_only_the_named_property() {
        let cfg = parse_overlay(
            r#"<kaltvox>
                <playlistDok>
                    <border>1</border>
                </playlistDok>
            </kaltvox>"#,
        )
        .unwrap();
        let block = cfg.block("playlistDok").unwrap();
        assert_eq!(block.props.get("border").map(String::as_str), Some("1"));
        assert_eq!(block.props.get("left").map(String::as_str), Some("8"));
        assert!(cfg.block("tracksDok").is_some());
    }

    #[test]
    fn hyphenated_style_names_match_css() {
        let cfg = parse_overlay(
            r#"<kaltvox>
                <playlistDok>
                    <border-color>#ff00aa</border-color>
                    <font-size>18</font-size>
                </playlistDok>
            </kaltvox>"#,
        )
        .unwrap();
        let block = cfg.block("playlistDok").unwrap();
        assert_eq!(block.props.get("borderColor").map(String::as_str), Some("#ff00aa"));
        assert_eq!(block.props.get("fontSize").map(String::as_str), Some("18"));
    }

    #[test]
    fn placement_follows_css_anchors() {
        let cfg = parse_overlay(DEFAULT_XML).unwrap();
        let title = place(cfg.block("titleBar").unwrap(), 1280.0, 760.0);
        assert!((title.x - 0.0).abs() < 0.1);
        assert!((title.y - 0.0).abs() < 0.1);
        assert!((title.w - 1280.0).abs() < 0.1);
        assert!((title.h - 36.0).abs() < 0.1);

        let tracks = place(cfg.block("tracksDok").unwrap(), 1280.0, 760.0);
        assert!((tracks.x - 284.0).abs() < 0.1);
        assert!((tracks.y - 68.0).abs() < 0.1);
        assert!((tracks.w - (1280.0 - 284.0 - 292.0)).abs() < 0.1);
        assert!((tracks.h - (760.0 - 68.0 - 104.0)).abs() < 0.1);

        let now = place(cfg.block("nowPlaying").unwrap(), 1280.0, 760.0);
        assert!((now.w - 276.0).abs() < 0.1);
        assert!((now.x - (1280.0 - 8.0 - 276.0)).abs() < 0.1);

        let settings = place(cfg.block("settings").unwrap(), 1000.0, 500.0);
        assert!((settings.x - 250.0).abs() < 0.1);
        assert!((settings.y - 125.0).abs() < 0.1);
        assert!((settings.w - 500.0).abs() < 0.1);
        assert!((settings.h - 250.0).abs() < 0.1);
        assert!(!visible(cfg.block("settings").unwrap()));
    }

    #[test]
    fn session_roundtrip_keeps_library_path() {
        let mut cfg = parse_overlay(DEFAULT_XML).unwrap();
        cfg.music_dir = Some(PathBuf::from("/music/library"));
        cfg.volume = 0.42;
        cfg.last_playlist = Some("Night & Bus".into());
        cfg.language = Some("de".into());
        cfg.accent_color = Some("cyan".into());
        cfg.window_width = 1400.0;
        cfg.window_height = 800.0;
        cfg.neo_window_width = Some(1360.0);
        cfg.neo_window_height = Some(740.0);
        cfg.thumb_size = 52.0;
        cfg.thumb_blur = 1.5;
        cfg.discord_rpc = true;
        cfg.discord_client_id = "123456789012345678".into();
        let again = parse_overlay(&cfg.to_xml()).unwrap();
        assert_eq!(again.music_dir, cfg.music_dir);
        assert!((again.volume - 0.42).abs() < 0.001);
        assert_eq!(again.last_playlist.as_deref(), Some("Night & Bus"));
        assert_eq!(again.language.as_deref(), Some("de"));
        assert_eq!(again.accent_color.as_deref(), Some("cyan"));
        assert_eq!(again.window_width, 1400.0);
        assert_eq!(again.window_height, 800.0);
        assert_eq!(again.neo_window_width, Some(1360.0));
        assert_eq!(again.neo_window_height, Some(740.0));
        assert!((again.thumb_size - 52.0).abs() < 0.01);
        assert!((again.thumb_blur - 1.5).abs() < 0.01);
        assert!(again.discord_rpc);
        assert_eq!(again.discord_client_id, "123456789012345678");
        assert_eq!(normalize_accent_color("default"), None);
        assert_eq!(normalize_accent_color("AUTO"), None);
        assert_eq!(normalize_accent_color("Purple"), Some("purple".into()));
        assert_eq!(normalize_accent_color("#1ED760"), Some("#1ed760".into()));
        assert_eq!(normalize_accent_color("invalid"), None);
        assert_eq!(
            again.block("playlistDok").unwrap().props.get("border").map(String::as_str),
            Some("2")
        );
    }

    #[test]
    fn default_install_config_has_half_px_thumb_blur_and_empty_music_dir() {
        let cfg = parse_overlay(DEFAULT_XML).unwrap();
        assert!((cfg.thumb_blur - 0.5).abs() < 0.001);
        assert!(cfg.music_dir.is_none());
        assert!(cfg.last_playlist.is_none());
        assert!(!cfg.discord_rpc);
        assert!(cfg.discord_client_id.is_empty());
    }

    #[test]
    fn ui_js_path_targets_expected_location() {
        let path = ui_js_path();
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("ui.js"));
        if !cfg!(feature = "testui") {
            assert_eq!(path.parent(), config_path().parent());
        }
    }
}
