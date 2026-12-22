//! The Rust standard library of the toolchain in use: the packages vendored in its
//! `rust-src` component, and the Rust project's own licence texts.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::licenses_files::read_license_files;
use crate::licenses_text::{Component, fallback};
use crate::util::root;

/// The Rust project's licence texts (kept in the repository: the `minimal` profile has no docs).
const MIT: &str = include_str!("../licenses/rust/MIT.txt");
const APACHE_2: &str = include_str!("../licenses/rust/Apache-2.0.txt");
const UNICODE_3: &str = include_str!("../licenses/rust/Unicode-3.0.txt");
/// The copyright holder, as written in the Rust project's `COPYRIGHT.html`.
pub(crate) const HOLDER: &str = "The Rust Project Developers (see https://thanks.rust-lang.org)";
/// The vendored packages, relative to the sysroot.
const VENDOR: &str = "lib/rustlib/src/rust/library/vendor";

/// Runs `rustc` with `args` in the repository, so its toolchain file applies.
fn rustc(args: &[&str]) -> Result<String, String> {
    let output = Command::new("rustc")
        .args(args)
        .current_dir(root())
        .output()
        .map_err(|error| format!("rustc {}: {error}", args.join(" ")))?;
    if !output.status.success() {
        return Err(format!("rustc {}: {}", args.join(" "), output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The toolchain's version, such as `1.100.0`, from `rustc --version`.
fn version() -> Result<String, String> {
    let line = rustc(&["--version"])?;
    line.split_whitespace()
        .nth(1)
        .map(str::to_owned)
        .ok_or_else(|| format!("unexpected `rustc --version`: {line}"))
}

/// The values of the quoted strings on a `key = [...]` or `key = "..."` line.
fn quoted(line: &str) -> Vec<String> {
    line.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The licence texts of a vendored package: its licence files, else the standard text of
/// its `license` from `Cargo.toml`, with its `authors` as holders (as for crates).
fn package_texts(dir: &Path, name: &str, folder: &str) -> Result<Vec<String>, String> {
    let files = read_license_files(dir, None).map_err(|error| format!("{folder}: {error}"))?;
    if !files.is_empty() {
        return Ok(files);
    }
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml"))
        .map_err(|error| format!("{folder}: no licence file and no Cargo.toml: {error}"))?;
    let line = |key: &str| {
        manifest
            .lines()
            .find(|line| line.trim_start().starts_with(key))
            .map_or_else(Vec::new, quoted)
    };
    let spdx = line("license =").first().cloned().unwrap_or_default();
    let authors = line("authors =");
    let holders = if authors.is_empty() {
        format!("the {name} authors")
    } else {
        authors.join(", ")
    };
    fallback(&spdx, &holders).map_err(|error| format!("{folder}: {error}"))
}

/// One component per vendored package, named from its folder (`name-version`), with the
/// licence files of that folder. A missing folder or a package without licence files fails.
fn vendored(sysroot: &Path) -> Result<Vec<Component>, String> {
    let dir = sysroot.join(VENDOR);
    let fail = |error: std::io::Error| {
        format!(
            "{}: {error} (the rust-src component provides it)",
            dir.display()
        )
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        if !path.is_dir() {
            continue;
        }
        let folder = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        let folder = folder.unwrap_or_default();
        let (name, version) = folder
            .rsplit_once('-')
            .ok_or_else(|| format!("{folder}: not `name-version`"))?;
        let texts = package_texts(&path, name, &folder)?;
        found.push(Component {
            label: format!("{name} {version} (in the Rust standard library)"),
            texts,
        });
    }
    Ok(found)
}

/// The Rust standard library components of the toolchain in use.
pub(crate) fn components() -> Result<Vec<Component>, String> {
    let sysroot = PathBuf::from(rustc(&["--print", "sysroot"])?);
    let version = version()?;
    let project = Component {
        label: format!("Rust standard library {version}"),
        texts: vec![
            MIT.replace("<year> <copyright holders>", HOLDER),
            APACHE_2.to_owned(),
            UNICODE_3.to_owned(),
        ],
    };
    let mut found = vec![project];
    found.extend(vendored(&sysroot)?);
    Ok(found)
}
