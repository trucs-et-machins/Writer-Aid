//! Golden fixtures: vaults written by earlier releases, which every release must open.
//!
//! Fixtures are only ever added, never changed or removed: see
//! `docs/guides/change-the-vault-format.md`. Their passphrases and words are test-only.
//! Each vault fixture (`format-*`) holds a sync place (`v2/`, or `v3/` after a re-key), its
//! sealed secret and what it must decode to; each export fixture (`export-*`) a plain-text backup
//! every release must import (`export.rs`). The hash of its manifest lines is pinned in
//! [`RELEASED`].

mod add;
mod cases;
mod export;
mod export_meta;
mod older;
mod open;
mod rekey;
mod relations;
mod released;
mod story;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wa_domain::PageId;
use wa_sync::content_hash;
use wa_vault::{HEADER_FILE, Moved, Profile, Vault, fsx};

use super::{Device, files_under};
use crate::fence::Fence;
use crate::paths::Slot;
use crate::sync::rekeyed::generation;
use released::RELEASED;

/// What a fixture must decode to, and its test-only secrets.
#[derive(Serialize, Deserialize)]
struct Expected {
    /// Each opens the vault: one keyslot each.
    test_only_passphrases: Vec<String>,
    test_only_recovery_words: Vec<String>,
    /// The text sealed in `secret.sealed`.
    secret: String,
    /// The page to edit.
    edit: PageId,
    /// Every record by vault path, stamp included.
    records: BTreeMap<String, Value>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden")
}

/// The hash of every fixture file, as the manifest lists them.
fn hashes() -> BTreeMap<String, String> {
    let root = root();
    let files = files_under(&root).into_iter().filter_map(|(path, bytes)| {
        let name = super::slashed(&path, &root);
        name.contains('/').then(|| (name, content_hash(&bytes)))
    });
    files.collect()
}

fn manifest_text() -> String {
    fs::read_to_string(root().join("MANIFEST.sha256")).unwrap()
}

fn manifest() -> BTreeMap<String, String> {
    let text = manifest_text();
    let lines = text.lines().map(|line| {
        let (hash, name) = line.split_once("  ").unwrap();
        (name.to_owned(), hash.to_owned())
    });
    lines.collect()
}

/// The vault fixtures (`format-*`); export fixtures (`export-*`) are plain-text backups.
fn vaults() -> BTreeSet<String> {
    let names = fixtures().into_iter();
    names.filter(|name| name.starts_with("format-")).collect()
}

fn fixtures() -> BTreeSet<String> {
    let names = manifest().into_keys();
    names
        .map(|name| name.split('/').next().unwrap().to_owned())
        .collect()
}

/// Files by path, with their bytes.
type Files = Vec<(PathBuf, Vec<u8>)>;

/// The vault of fixture `name` as a device holds it: its slot, and each file by its path
/// in the vault folder. A re-keyed place keeps its objects in `v3/<vault id>/`, and a later
/// generation its header too, named by the stub in `v3/vault.json`.
fn local(name: &str) -> (Slot, Files) {
    let v3 = root().join(name).join(wa_sync::FORMAT3_DIR);
    let onward = fs::read(v3.join(HEADER_FILE)).ok();
    let onward = onward
        .as_deref()
        .and_then(Moved::parse)
        .and_then(|m| m.onward_id());
    let header_dir = onward.map_or_else(|| v3.clone(), |id| v3.join(generation(id)));
    let Ok(header) = Vault::read_header(&header_dir) else {
        let v2 = root().join(name).join(wa_sync::FORMAT_DIR);
        let files = files_under(&v2).into_iter();
        return (
            Slot::V2,
            files
                .map(|(path, bytes)| (inside(&path, &v2), bytes))
                .collect(),
        );
    };
    let objects = v3.join(generation(header.vault_id()));
    let mut files: Vec<_> = files_under(&objects)
        .into_iter()
        .map(|(path, bytes)| (inside(&path, &objects), bytes))
        .collect();
    if onward.is_none() {
        files.push((HEADER_FILE.into(), fs::read(v3.join(HEADER_FILE)).unwrap()));
    }
    let slot = onward.map_or(Slot::V3, Slot::Later);
    (slot, files)
}

fn inside(path: &Path, dir: &Path) -> PathBuf {
    path.strip_prefix(dir).unwrap().to_path_buf()
}

/// Writes the vault of fixture `name` into the folder `dir`.
fn write_local(name: &str, dir: &Path) {
    for (path, bytes) in local(name).1 {
        fsx::write_atomic(&dir.join(path), &bytes).unwrap();
    }
}

/// The fence that opens fixture `name`: a release build for a real vault.
fn fence_for(name: &str) -> Fence {
    let scratch = tempfile::tempdir().unwrap();
    write_local(name, scratch.path());
    match Vault::read_header(scratch.path()).unwrap().profile() {
        Profile::Real => Fence::Release,
        Profile::Synthetic => Fence::Dev,
    }
}

fn expected(name: &str) -> Expected {
    let bytes = fs::read(root().join(name).join("expected.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// A device behind `fence` that holds a copy of fixture `name` as its working copy.
fn copied(name: &str, fence: Fence) -> Device {
    let device = Device::new(fence);
    let slot = local(name).0;
    write_local(name, &device.manager.paths.at(slot.clone()).vault());
    if slot != Slot::V2 {
        device.manager.paths.activate(&slot).unwrap();
    }
    device.restart(fence)
}

#[test]
fn fixtures_are_only_ever_added() {
    assert!(!manifest().is_empty(), "there are fixtures");
    assert_eq!(hashes(), manifest(), "changed, removed or not listed");
}

#[test]
fn every_released_fixture_is_pinned_in_code() {
    let text = manifest_text();
    let mut found = BTreeMap::new();
    for name in fixtures() {
        let lines = text
            .lines()
            .filter(|line| line.contains(&format!("  {name}/")));
        let joined = lines.fold(String::new(), |mut all, line| {
            all.push_str(line);
            all.push('\n');
            all
        });
        found.insert(name, content_hash(joined.as_bytes()));
    }
    let pinned = RELEASED.map(|(name, hash)| (name.to_owned(), hash.to_owned()));
    assert_eq!(
        found,
        BTreeMap::from(pinned),
        "a fixture changed, or is not pinned"
    );
}
