//! The images of a generation that lost a rival re-key (ADR 0026, ADR 0027), sealed under the
//! older key into that key's `kept/`, from where [`carry`](super::carry) brings them to the
//! winner.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, VaultError, fsx, read_stored, seal_object, stored_ids};

use super::IMAGE_KINDS;

/// Seals the images of `ours` under `older`, into `kept` as `<folder>-<id>-lost.wa`, except
/// those `done` names (`<folder>/<id>.wa`). Returns the names of those that could not be
/// sealed: they stay in the losing folder, to try again. A damaged one stays there for good.
///
/// # Errors
/// A folder that cannot be listed.
pub(crate) fn stash(
    ours: &Vault,
    older: &Vault,
    kept: &Path,
    done: impl Fn(&str) -> bool,
) -> Result<BTreeSet<String>, VaultError> {
    let mut left = BTreeSet::new();
    for kind in IMAGE_KINDS {
        let folder = kind.folder().unwrap_or_default();
        for id in stored_ids(ours, kind)? {
            let object = Id::<()>::from_bytes(id);
            let name = format!("{folder}/{object}.wa");
            if done(&name) {
                continue;
            }
            let file = kept.join(format!("{folder}-{object}-lost.wa"));
            match stash_one(ours, older, (kind, &object), &file) {
                Ok(()) => {},
                Err(VaultError::Damaged) => {
                    log::warn!("a damaged image of a re-key that lost stays in its folder");
                },
                Err(_) => {
                    left.insert(name);
                },
            }
        }
    }
    Ok(left)
}

/// Seals one image of a losing generation under `older` into `file`.
fn stash_one(
    ours: &Vault,
    older: &Vault,
    (kind, object): (ObjectKind, &Id<()>),
    file: &Path,
) -> Result<(), VaultError> {
    let Some(plain) = read_stored(ours, kind, object)? else {
        return Ok(());
    };
    let sealed = seal_object(older, kind, object, &plain)?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fsx::write_atomic(file, &sealed).map_err(VaultError::from)
}
