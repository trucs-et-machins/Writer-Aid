//! The pins `rekey.remove_old` must not lose (ADR 0029, 10b): a pin of an older folder, or set
//! aside in an older or this `kept/`, is known from its file. A pin is here when its file opens
//! in the new generation. A marker of a removal is not a pin to keep, so it is skipped. Refusals
//! carry ids only, never a label.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use wa_api::{ApiError, LostImage};
use wa_domain::{Id, PinRecord};
use wa_vault::{ObjectKind, Vault, read_kept, read_stored, stored_ids};

use super::survey::{Known, both_listed, older_copies};
use crate::error::AppError;
use crate::load;
use crate::paths::Paths;
use crate::session::SessionManager;
use crate::session::follow::pins::kept_pins;

/// The pins known here and whether each is here, and whether an older copy opens.
pub(super) fn survey(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
) -> Result<Vec<Known>, AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let current = open.vault();
    let copies = older_copies(current, older)?;
    let mut opens: BTreeMap<[u8; 16], bool> = BTreeMap::new();
    let mut removed: BTreeSet<[u8; 16]> = BTreeSet::new();
    for (old, kept) in &copies {
        for id in stored_ids(old, ObjectKind::Pin)? {
            let object = Id::<()>::from_bytes(id);
            match read_stored(old, ObjectKind::Pin, &object) {
                Ok(Some(plain)) if is_marker(&plain) => {
                    removed.insert(id);
                },
                Ok(Some(_)) => *opens.entry(id).or_insert(false) = true,
                Ok(None) => {},
                Err(_) => {
                    opens.entry(id).or_insert(false);
                },
            }
        }
        note_kept(old, kept, &mut opens);
    }
    note_kept(current, &paths.kept(), &mut opens);
    let mut known = Vec::new();
    for (id, old_copy) in opens {
        if removed.contains(&id) {
            continue;
        }
        let here = matches!(
            read_stored(current, ObjectKind::Pin, &Id::<()>::from_bytes(id)),
            Ok(Some(_))
        );
        known.push(Known {
            id,
            image: LostImage {
                id: Id::<()>::from_bytes(id).to_string(),
                bytes: 0,
                name: None,
            },
            here,
            old_copy,
            kind: Kind::Pin,
        });
    }
    Ok(known)
}

/// Marks each pin set aside in `kept` as open when its bytes open with `vault`.
fn note_kept(vault: &Vault, kept: &Path, opens: &mut BTreeMap<[u8; 16], bool>) {
    for (id, file) in kept_pins(kept) {
        let readable = matches!(
            read_kept(vault, ObjectKind::Pin, &Id::<()>::from_bytes(id), &file),
            Ok(Some(_))
        );
        *opens.entry(id).or_insert(false) |= readable;
    }
}

/// Whether a stored pin is a marker of a removal.
fn is_marker(plain: &[u8]) -> bool {
    matches!(
        load::parse::<PinRecord>(plain),
        Some((PinRecord::Gone(_), _))
    )
}

/// What a surveyed item is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A picture: its metadata and bytes.
    Image,
    /// A pin record (ADR 0029).
    Pin,
}

/// Whether the listing holds the new generation's file of `item`: both files of an image, or
/// the file of a pin.
pub(super) fn listed_here(listed: &[String], item: &Known) -> bool {
    if item.kind == Kind::Pin {
        let name = format!("{}.wa", Id::<()>::from_bytes(item.id));
        listed.contains(&format!("pins/{name}"))
    } else {
        both_listed(listed, &item.id)
    }
}
