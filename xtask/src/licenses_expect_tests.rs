//! Expectations written by hand from the origins of the notices. Each line must sit in the
//! text shown under its own "Used by" label of the rendered file.

use std::path::PathBuf;
use std::process::Command;

use crate::licenses_borrowed;
use crate::licenses_installer;
use crate::licenses_rust;
use crate::licenses_text::{group, render};
use crate::util::root;

const RULE: &str = "================================";
const SHIPPED: [&str; 4] = [
    "image-webp 0.2.5",
    "jpeg-decoder 0.3.2",
    "png 0.18.1",
    "simd-adler32 0.3.10",
];
const IMAGE_WEBP: &str = "image-webp 0.2.5 (borrowed code: libwebp and RFC 6386)";
const JPEG_DECODER: &str = "jpeg-decoder 0.3.2 (borrowed code: stb and the Independent JPEG Group)";
const PNG: &str = "png 0.18.1 (borrowed code: stb and oxipng)";
const CHROMIUM: &str = "simd-adler32 0.3.10 (borrowed code: Chromium)";
const WEBVIEW2: &str = "WebView2 loader (Microsoft WebView2 1.0.3650.58)";
const NSIS_UTILS: &str = "nsis_tauri_utils 0.5.3";
const NSIS_LZMA: &str = "NSIS LZMA compression module (source)";
const JACKSON_DATABIND: &str = "Jackson NOTICE (jackson-databind 2.15.3)";
const JACKSON_CORE: &str = "Jackson NOTICE (jackson-core 2.15.3)";
const ANDROID: &str = "AndroidX, Material and Kotlin libraries (Android)";
const RUST: &str = "Rust standard library 1.100.0";
const WIX: &str = "WiX Toolset 3.14.1 (helper and dialogs in the Windows msi)";

/// (label, line): the line must be under a block whose "Used by" names the label.
const EXPECTED: &[(&str, &str)] = &[
    (
        IMAGE_WEBP,
        "Copyright (c) 2010, Google Inc. All rights reserved.",
    ),
    (
        IMAGE_WEBP,
        "Copyright (c) 2010, 2011, Google Inc.  All rights reserved.",
    ),
    (JPEG_DECODER, "Copyright (c) 2017 Sean Barrett"),
    (JPEG_DECODER, "Thomas G. Lane, Guido Vollbeding."),
    (
        JPEG_DECODER,
        "Copyright (C) 2009, 2011, 2015, 2022-2023, 2025, D. R. Commander.",
    ),
    (PNG, "Copyright (c) 2017 Sean Barrett"),
    (PNG, "Copyright (c) 2016 Joshua Holmer"),
    (CHROMIUM, "Copyright 2015 The Chromium Authors"),
    (
        WEBVIEW2,
        "Copyright (C) Microsoft Corporation. All rights reserved.",
    ),
    (WEBVIEW2, "NOTICES AND INFORMATION"),
    (NSIS_UTILS, "Tauri Programme within The Commons Conservancy"),
    (NSIS_LZMA, "Special exception for LZMA compression module"),
    (
        NSIS_LZMA,
        "Its source code: https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13-src.tar.bz2/download",
    ),
    (
        JACKSON_DATABIND,
        "Copyright 2007-, Tatu Saloranta (tatu.saloranta@iki.fi)",
    ),
    (
        JACKSON_CORE,
        "jackson-core bundles a shaded copy of FastDoubleParser",
    ),
    (
        JACKSON_CORE,
        "This is a Java port of Daniel Lemire's fast_float project.",
    ),
    (JACKSON_CORE, "Copyright 2022 Tim Buktu"),
    (JACKSON_CORE, "Version 2.0, January 2004"),
    (ANDROID, "androidx.activity:activity-ktx 1.10.1"),
    (ANDROID, "kotlinx:coroutines_core 1.9.0"),
    (ANDROID, "Version 2.0, January 2004"),
    (
        RUST,
        "Copyright (c) The Rust Project Developers (see https://thanks.rust-lang.org)",
    ),
    (RUST, "Version 2.0, January 2004"),
    (RUST, "UNICODE LICENSE V3"),
    (
        WIX,
        "This software is released under the Microsoft Reciprocal License (MS-RL)",
    ),
    (
        WIX,
        "Its source is published beside the msi in each release as wix-3.14.1-source.zip.",
    ),
];

/// Collapses all whitespace, so spacing differences between copies do not matter.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Renders the listed crates, the installer parts and the Rust standard library.
fn rendered() -> String {
    let shipped: Vec<String> = SHIPPED.iter().map(|label| (*label).to_owned()).collect();
    let mut components = licenses_borrowed::components(&shipped).unwrap();
    components.extend(licenses_installer::components());
    components.extend(licenses_rust::components().unwrap());
    render(components.len(), &[], &group(&components))
}

/// The (header, text) pairs of the "Used by" blocks of a rendered file.
fn blocks(out: &str) -> Vec<(String, String)> {
    let pieces: Vec<&str> = out.split(RULE).collect();
    pieces
        .windows(2)
        .filter_map(|pair| match pair {
            [header, text] if header.trim().starts_with("Used by: ") => {
                Some((header.trim().to_owned(), (*text).to_owned()))
            },
            _ => None,
        })
        .collect()
}

/// Whether a block whose header names `label` has `line` in its text.
fn holds(out: &str, label: &str, line: &str) -> bool {
    blocks(out)
        .iter()
        .any(|(header, text)| header.contains(label) && flat(text).contains(&flat(line)))
}

/// The sysroot of the toolchain in use, from `rustc --print sysroot`.
fn sysroot() -> PathBuf {
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .current_dir(root())
        .output()
        .unwrap();
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
}

#[test]
fn every_expected_line_sits_under_its_own_label() {
    let out = rendered();
    for (label, line) in EXPECTED.iter().copied() {
        assert!(holds(&out, label, line), "{label}: {line}");
    }
}

#[test]
fn the_wix_commit_in_release_yml_is_the_one_in_sources() {
    let workflow = std::fs::read_to_string(root().join(".github/workflows/release.yml")).unwrap();
    let sources = std::fs::read_to_string(root().join("xtask/licenses/SOURCES.md")).unwrap();
    let pinned = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("WIX_COMMIT:"))
        .and_then(|rest| rest.split_whitespace().next())
        .expect("release.yml pins WIX_COMMIT");
    assert!(sources.contains(pinned), "SOURCES.md lacks {pinned}");
    assert!(
        workflow.contains("wix-3.14.1-source.zip"),
        "release.yml names another WiX source"
    );
}

#[test]
fn the_android_list_names_48_libraries() {
    let out = rendered();
    let list = blocks(&out)
        .into_iter()
        .find(|(header, text)| {
            header.contains(ANDROID) && text.contains("androidx.activity:activity-ktx")
        })
        .map(|(_, text)| text)
        .unwrap();
    assert_eq!(
        list.lines().filter(|line| line.starts_with("  ")).count(),
        48
    );
}

#[test]
fn every_vendored_folder_is_a_component() {
    let dir = sysroot().join("lib/rustlib/src/rust/library/vendor");
    let mut expected: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| {
            let folder = path.file_name().unwrap().to_string_lossy().into_owned();
            let (name, version) = folder.rsplit_once('-').unwrap();
            format!("{name} {version} (in the Rust standard library)")
        })
        .collect();
    expected.sort();
    let mut found: Vec<String> = licenses_rust::components()
        .unwrap()
        .into_iter()
        .map(|component| component.label)
        .filter(|label| label.ends_with("(in the Rust standard library)"))
        .collect();
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn the_rust_holder_matches_the_copyright_file() {
    let recorded = include_str!("../licenses/rust/COPYRIGHT-holder.txt");
    assert_eq!(recorded.trim_end(), licenses_rust::HOLDER);
}
