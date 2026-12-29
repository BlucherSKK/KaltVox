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

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FALLBACK_UI_JS: &str = r#"(function(){var r=document.getElementById("app");if(r){r.innerHTML='<div class="kv-boot-error"><h1>KaltVox UI bundle missing</h1><pre>Build ui/dist/ui.js with ./scripts/build-ui.sh and delete ui.js in the config directory to regenerate it.</pre></div>';}})();"#;

fn watch_dir_recursive(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            println!("cargo:rerun-if-changed={}", path.display());
            watch_dir_recursive(&path);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

fn prepare_default_ui_js(out_dir: &Path) {
    let out_file = out_dir.join("default_ui.js");
    if env::var_os("CARGO_FEATURE_TESTUI").is_some() {
        fs::write(&out_file, "// testui reads ui/dist/ui.js from disk\n")
            .expect("failed to write testui placeholder default_ui.js");
        return;
    }

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let dist_js = manifest_dir.join("ui").join("dist").join("ui.js");
    let src_dir = manifest_dir.join("ui").join("src");
    let entry_ts = src_dir.join("main.ts");

    println!("cargo:rerun-if-changed={}", dist_js.display());
    println!("cargo:rerun-if-changed={}", src_dir.display());
    watch_dir_recursive(&src_dir);

    if dist_js.is_file() {
        fs::copy(&dist_js, &out_file).expect("failed to copy ui/dist/ui.js to OUT_DIR");
        return;
    }

    if entry_ts.is_file() {
        let status = Command::new("esbuild")
            .arg(&entry_ts)
            .arg("--bundle")
            .arg("--minify")
            .arg("--format=iife")
            .arg("--target=es2022")
            .arg(format!("--outfile={}", out_file.display()))
            .status();
        match status {
            Ok(st) if st.success() => return,
            Ok(st) => {
                println!(
                    "cargo:warning=esbuild exited with {st}; embedding fallback default_ui.js"
                );
            }
            Err(err) => {
                println!(
                    "cargo:warning=esbuild not available ({err}); embedding fallback default_ui.js"
                );
            }
        }
    } else {
        println!(
            "cargo:warning=ui/dist/ui.js and ui/src/main.ts not found; embedding fallback default_ui.js"
        );
    }

    fs::write(&out_file, FALLBACK_UI_JS).expect("failed to write fallback default_ui.js");
}

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    prepare_default_ui_js(&out_dir);
    tauri_build::build();
}
