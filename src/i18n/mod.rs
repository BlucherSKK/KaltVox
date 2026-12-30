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

//! Rust-side internationalization across 48 Arch Linux languages.
//! Each language resides in `src/i18n/<code>/mod.rs` exposing `STRINGS: &[(&str, &str)]`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

mod ar;
mod az;
mod be;
mod bg;
mod ca;
mod cs;
mod da;
mod de;
mod el;
mod en;
mod es;
mod et;
mod eu;
mod fa;
mod fi;
mod fr;
mod gl;
mod he;
mod hi;
mod hr;
mod hu;
mod hy;
mod id;
mod is;
mod it;
mod ja;
mod ka;
mod kk;
mod ko;
mod lt;
mod lv;
mod nb;
mod nl;
mod pl;
mod pt;
mod ro;
mod ru;
mod sk;
mod sl;
mod sr;
mod sv;
mod th;
mod tr;
mod uk;
mod uz;
mod vi;
mod zh;
mod zh_tw;

pub struct LanguagePack {
    pub code: &'static str,
    pub native_name: &'static str,
    pub strings: &'static [(&'static str, &'static str)],
}

macro_rules! lang_pack {
    ($m:ident) => {
        LanguagePack {
            code: $m::CODE,
            native_name: $m::NATIVE_NAME,
            strings: $m::STRINGS,
        }
    };
}

pub const LANGUAGES: &[LanguagePack] = &[
    lang_pack!(ar),
    lang_pack!(az),
    lang_pack!(be),
    lang_pack!(bg),
    lang_pack!(ca),
    lang_pack!(cs),
    lang_pack!(da),
    lang_pack!(de),
    lang_pack!(el),
    lang_pack!(en),
    lang_pack!(es),
    lang_pack!(et),
    lang_pack!(eu),
    lang_pack!(fa),
    lang_pack!(fi),
    lang_pack!(fr),
    lang_pack!(gl),
    lang_pack!(he),
    lang_pack!(hi),
    lang_pack!(hr),
    lang_pack!(hu),
    lang_pack!(hy),
    lang_pack!(id),
    lang_pack!(is),
    lang_pack!(it),
    lang_pack!(ja),
    lang_pack!(ka),
    lang_pack!(kk),
    lang_pack!(ko),
    lang_pack!(lt),
    lang_pack!(lv),
    lang_pack!(nb),
    lang_pack!(nl),
    lang_pack!(pl),
    lang_pack!(pt),
    lang_pack!(ro),
    lang_pack!(ru),
    lang_pack!(sk),
    lang_pack!(sl),
    lang_pack!(sr),
    lang_pack!(sv),
    lang_pack!(th),
    lang_pack!(tr),
    lang_pack!(uk),
    lang_pack!(uz),
    lang_pack!(vi),
    lang_pack!(zh),
    lang_pack!(zh_tw),
];

static ACTIVE_LANG_IDX: AtomicUsize = AtomicUsize::new(usize::MAX);

pub fn all_languages() -> &'static [LanguagePack] {
    LANGUAGES
}

fn lang_index(code: &str) -> Option<usize> {
    LANGUAGES.iter().position(|p| p.code == code)
}

fn is_c_locale(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let base = trimmed.split('@').next().unwrap_or(trimmed);
    let base = base.split('.').next().unwrap_or(base);
    base.eq_ignore_ascii_case("c") || base.eq_ignore_ascii_case("posix")
}

pub fn parse_locale(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let no_mod = trimmed.split('@').next().unwrap_or(trimmed);
    let no_enc = no_mod.split('.').next().unwrap_or(no_mod);
    let norm = no_enc.to_ascii_lowercase().replace('-', "_");
    if norm.is_empty() || norm == "c" || norm == "posix" {
        return None;
    }

    let candidate = match norm.as_str() {
        "zh_tw" | "zh_hk" | "zh_mo" | "zh_hant" => "zh_tw",
        "zh" | "zh_cn" | "zh_sg" | "zh_hans" | "cmn" => "zh",
        other => {
            let primary = other.split('_').next().unwrap_or(other);
            match primary {
                "no" | "nn" | "nb" => "nb",
                "iw" => "he",
                "in" => "id",
                "sh" => "sr",
                "bs" => "hr",
                p => p,
            }
        }
    };

    LANGUAGES.iter().find(|p| p.code == candidate).map(|p| p.code)
}

fn detect_from_env_values(
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
    language: Option<&str>,
) -> &'static str {
    for val in [lc_all, lc_messages, lang].into_iter().flatten() {
        let trimmed = val.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_c_locale(trimmed) {
            return "en";
        }
        if let Some(code) = parse_locale(trimmed) {
            return code;
        }
        break;
    }

    if let Some(list) = language {
        for entry in list.split(':') {
            if let Some(code) = parse_locale(entry) {
                return code;
            }
        }
    }

    "en"
}

pub fn detect_system_lang() -> &'static str {
    let lc_all = std::env::var("LC_ALL").ok();
    let lc_messages = std::env::var("LC_MESSAGES").ok();
    let lang = std::env::var("LANG").ok();
    let language = std::env::var("LANGUAGE").ok();
    detect_from_env_values(
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
        language.as_deref(),
    )
}

pub fn resolve_lang(configured: Option<&str>) -> &'static str {
    if let Some(raw) = configured {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            if let Some(code) = parse_locale(trimmed) {
                return code;
            }
        }
    }
    detect_system_lang()
}

pub fn set_active_lang(configured: Option<&str>) -> &'static str {
    let code = resolve_lang(configured);
    if let Some(idx) = lang_index(code) {
        ACTIVE_LANG_IDX.store(idx, Ordering::Relaxed);
    }
    code
}

pub fn active_lang() -> &'static str {
    let idx = ACTIVE_LANG_IDX.load(Ordering::Relaxed);
    if idx < LANGUAGES.len() {
        LANGUAGES[idx].code
    } else {
        set_active_lang(None)
    }
}

pub fn pack(code: &str) -> &'static LanguagePack {
    let resolved = parse_locale(code).unwrap_or("en");
    LANGUAGES
        .iter()
        .find(|p| p.code == resolved)
        .or_else(|| LANGUAGES.iter().find(|p| p.code == "en"))
        .unwrap_or(&LANGUAGES[0])
}

pub fn tr<'a>(lang: &str, key: &'a str) -> &'a str {
    if let Some((_, val)) = pack(lang).strings.iter().find(|(k, _)| *k == key) {
        return val;
    }
    if let Some((_, val)) = en::STRINGS.iter().find(|(k, _)| *k == key) {
        return val;
    }
    key
}

pub fn tr_fmt(lang: &str, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(lang, key).to_string();
    for (k, v) in args {
        let needle = format!("{{{k}}}");
        out = out.replace(&needle, v);
    }
    out
}

pub fn translations_map(lang: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in en::STRINGS {
        map.insert((*k).to_string(), (*v).to_string());
    }
    for (k, v) in pack(lang).strings {
        map.insert((*k).to_string(), (*v).to_string());
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn extract_placeholders(s: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = s;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            if let Some(end) = after.find('}') {
                let name = &after[..end];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    out.insert(name.to_string());
                }
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
        out
    }

    #[test]
    fn all_48_language_packs_are_sorted_unique_and_complete() {
        assert_eq!(LANGUAGES.len(), 48);

        let codes: Vec<&str> = LANGUAGES.iter().map(|p| p.code).collect();
        let mut sorted = codes.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(codes, sorted, "LANGUAGES must be sorted and unique");

        let en_keys: BTreeSet<&str> = en::STRINGS.iter().map(|(k, _)| *k).collect();
        assert_eq!(en_keys.len(), 107);
        let en_placeholders: BTreeMap<&str, BTreeSet<String>> =
            en::STRINGS.iter().map(|(k, v)| (*k, extract_placeholders(v))).collect();

        for lp in LANGUAGES {
            assert!(!lp.native_name.trim().is_empty(), "empty native_name for {}", lp.code);
            let mut seen = BTreeSet::new();
            for (k, v) in lp.strings {
                assert!(seen.insert(*k), "duplicate key '{k}' in {}", lp.code);
                assert!(!v.trim().is_empty(), "empty value for '{k}' in {}", lp.code);
                assert_eq!(
                    extract_placeholders(v),
                    en_placeholders[k],
                    "placeholder mismatch for '{k}' in {}",
                    lp.code
                );
            }
            assert_eq!(seen, en_keys, "key mismatch in {}", lp.code);
        }
    }

    #[test]
    fn unknown_artist_is_replaced_with_localized_label() {
        assert_eq!(tr("ru", "unknown_artist"), "Неизвестен");
        assert_eq!(tr("en", "unknown_artist"), "Unknown");
        assert_eq!(tr("de", "unknown_artist"), "Unbekannt");
    }

    #[test]
    fn parse_locale_and_env_detection() {
        assert_eq!(parse_locale("ru_RU.UTF-8"), Some("ru"));
        assert_eq!(parse_locale("en_US.utf8"), Some("en"));
        assert_eq!(parse_locale("zh_TW.UTF-8"), Some("zh_tw"));
        assert_eq!(parse_locale("zh_HK.UTF-8"), Some("zh_tw"));
        assert_eq!(parse_locale("zh_CN.UTF-8"), Some("zh"));
        assert_eq!(parse_locale("nb_NO.UTF-8"), Some("nb"));
        assert_eq!(parse_locale("nn_NO.UTF-8"), Some("nb"));
        assert_eq!(parse_locale("no_NO"), Some("nb"));
        assert_eq!(parse_locale("pt_BR.UTF-8"), Some("pt"));
        assert_eq!(parse_locale("C.UTF-8"), None);
        assert_eq!(parse_locale("POSIX"), None);
        assert_eq!(parse_locale("xx_ZZ"), None);

        assert_eq!(
            detect_from_env_values(Some("de_DE.UTF-8"), Some("fr_FR"), Some("ru_RU"), None),
            "de"
        );
        assert_eq!(detect_from_env_values(None, Some("fr_FR.UTF-8"), Some("ru_RU"), None), "fr");
        assert_eq!(detect_from_env_values(None, None, Some("C.UTF-8"), Some("ru:en")), "en");
        assert_eq!(detect_from_env_values(None, None, Some("POSIX"), None), "en");
        assert_eq!(detect_from_env_values(None, None, Some("ru_RU.UTF-8"), None), "ru");
        assert_eq!(detect_from_env_values(None, None, None, Some("xx:uk:en")), "uk");
        assert_eq!(detect_from_env_values(None, None, None, None), "en");

        assert_eq!(resolve_lang(Some("ja")), "ja");
        assert_eq!(resolve_lang(Some("zh-TW")), "zh_tw");
        assert_eq!(resolve_lang(Some("auto")), detect_system_lang());
        assert_eq!(resolve_lang(None), detect_system_lang());
    }

    #[test]
    fn tr_fmt_substitutes_placeholders() {
        assert_eq!(tr_fmt("en", "scan_progress", &[("done", "5"), ("total", "10")]), "5 of 10");
        assert_eq!(tr_fmt("ru", "scan_progress", &[("done", "5"), ("total", "10")]), "5 из 10");
        assert_eq!(tr("en", "nonexistent_key"), "nonexistent_key");
    }
}
