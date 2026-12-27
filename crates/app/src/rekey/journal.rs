//! The journal of a re-key, `v3/local/rekey.json`, and its stage `v3/local/rekey/`.
//!
//! It holds no key: until the switch the new vault opens only with the new passphrase,
//! and after it the new words come from the new vault.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wa_domain::VaultId;
use wa_vault::{Format, fsx};

use crate::error::AppError;
use crate::paths::Paths;

/// How far a re-key got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Journal {
    /// The new vault.
    pub(super) vault_id: VaultId,
    /// Files to send.
    pub(super) total: u32,
    /// The header switch was sent: the place may name the new vault, so the re-key can
    /// only go on.
    #[serde(default)]
    pub(super) switching: bool,
    /// The new vault is in use; its words wait to be confirmed.
    #[serde(default)]
    pub(super) words: bool,
    /// Ids (never names) of the images the re-key left out: damaged or missing when copied.
    #[serde(default)]
    pub(super) skipped: Vec<String>,
    /// Vault paths of the pages, pins and other records it left out, for the same reasons.
    #[serde(default)]
    pub(super) left_out: Vec<String>,
}

fn file(paths: &Paths) -> PathBuf {
    paths.of(Format::V3).local().join("rekey.json")
}

/// The folder the new vault is staged in.
pub(super) fn stage(paths: &Paths) -> PathBuf {
    paths.of(Format::V3).local().join("rekey")
}

/// The journal, if a re-key is under way; a damaged one counts as none.
pub(super) fn load(paths: &Paths) -> Option<Journal> {
    let bytes = fsx::read_optional(&file(paths)).ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// Writes the journal.
pub(super) fn save(paths: &Paths, journal: &Journal) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(journal).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&file(paths), &bytes)?;
    Ok(())
}

/// Ends the re-key: no journal left.
pub(super) fn remove(paths: &Paths) -> Result<(), AppError> {
    fsx::remove_optional(&file(paths))?;
    Ok(())
}

/// Removes the stage, if any.
pub(super) fn drop_stage(paths: &Paths) -> Result<(), AppError> {
    match std::fs::remove_dir_all(stage(paths)) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _gone => Ok(()),
    }
}

/// Whether the vault `journal` makes is the one in use here.
pub(super) fn in_use(paths: &Paths, journal: &Journal) -> bool {
    crate::sync::rekeyed::local_header(paths)
        .is_ok_and(|header| header.vault_id() == journal.vault_id)
}

/// Files by `/`-separated path, with their bytes.
pub(super) type Files = Vec<(String, Vec<u8>)>;

/// Every file under `dir`, sorted.
pub(super) fn files(dir: &Path) -> Result<Files, AppError> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let inside = path.strip_prefix(dir).map_err(|_err| AppError::Malformed)?;
            let names: Vec<_> = inside.iter().filter_map(|name| name.to_str()).collect();
            found.push((names.join("/"), std::fs::read(&path)?));
        }
    }
    found.sort();
    Ok(found)
}
