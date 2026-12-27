//! The note that a losing generation's versions are set aside: under which older key, and the
//! hash of each encrypted file as it was then. A file written or changed since, by any code,
//! no longer matches, so it is known to wait without anyone having to say so.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use wa_domain::VaultId;
use wa_sync::content_hash;
use wa_vault::{ObjectKind, fsx};

use crate::error::AppError;
use crate::load::Object;
use crate::paths::{Paths, lost_note};
use crate::session::follow::{kept_object, listed};

/// The encrypted files of a slot by name, each with its hash; `None` if it cannot be read.
pub(super) type Files = BTreeMap<String, Option<String>>;

/// What is set aside of a generation that lost.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Note {
    /// The older generation whose key it is sealed under.
    base: VaultId,
    /// Hash of each file set aside, by name.
    files: BTreeMap<String, String>,
}

impl Note {
    /// The note for `base` after `files` were set aside, except those named in `left`.
    pub(super) fn new(base: VaultId, files: Files, left: &BTreeSet<String>) -> Self {
        let files = files
            .into_iter()
            .filter(|(name, _hash)| !left.contains(name))
            .filter_map(|(name, hash)| Some((name, hash?)))
            .collect();
        Self { base, files }
    }

    /// The note in `slot` for `base`. None for another base, or without a list of files: an
    /// older version of the app wrote that one and did not see later edits.
    ///
    /// # Errors
    /// The disk's.
    pub(super) fn read(slot: &Paths, base: VaultId) -> Result<Option<Self>, AppError> {
        let bytes = fsx::read_optional(&lost_note(slot))?;
        let note = bytes.and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok());
        Ok(note.filter(|note| note.base == base))
    }

    /// Writes the note into `slot`.
    ///
    /// # Errors
    /// The disk's.
    pub(super) fn write(&self, slot: &Paths) -> Result<(), AppError> {
        let bytes = serde_json::to_vec(self).map_err(|_err| AppError::Malformed)?;
        Ok(fsx::write_atomic(&lost_note(slot), &bytes)?)
    }

    /// Whether every one of `files` is set aside as it is now.
    pub(super) fn covers(&self, files: &Files) -> bool {
        files.keys().all(|name| self.holds(files, name))
    }

    /// Whether the file `name` of `files` is set aside as it is now.
    pub(super) fn holds(&self, files: &Files, name: &str) -> bool {
        let now = files.get(name).and_then(Option::as_ref);
        now.is_some_and(|hash| self.files.get(name) == Some(hash))
    }
}

/// Every object file of `slot`, and every version in its `local/conflicts/`.
///
/// # Errors
/// A folder that cannot be listed.
pub(super) fn files(slot: &Paths) -> Result<Files, AppError> {
    let mut found = Files::new();
    for folder in ObjectKind::SYNCED
        .into_iter()
        .filter_map(ObjectKind::folder)
    {
        for file in listed(&slot.vault().join(folder))? {
            let name = format!("{folder}/{}", name_of(&file));
            if Object::parse(&name).is_some() {
                found.insert(name, hash(&file));
            }
        }
    }
    for file in listed(&slot.kept())? {
        if kept_object(&file).is_some() {
            found.insert(format!("conflicts/{}", name_of(&file)), hash(&file));
        }
    }
    Ok(found)
}

/// The last part of a path, empty if it is no text.
fn name_of(file: &Path) -> &str {
    let name = file.file_name().and_then(|name| name.to_str());
    name.unwrap_or_default()
}

/// The hash of the encrypted bytes of `file`.
fn hash(file: &Path) -> Option<String> {
    let bytes = fsx::read_optional(file).ok().flatten()?;
    Some(content_hash(&bytes))
}
