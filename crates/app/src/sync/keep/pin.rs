//! Keeping a pin version that lost (ADR 0029): as a copy flagged `conflict`, under an id every
//! device derives the same way (ADR 0013), so that devices keep the same copy and settle. A
//! removal holds nothing to keep, and a version that says the same pin as the winner adds none.
//! A copy the writer has since removed or edited has been dealt with, so it is not made again.

use wa_domain::{Pin, PinId, PinRecord, Timestamp};
use wa_sync::Content;
use wa_sync::SyncError;
use wa_sync::lineage::Lineage;
use wa_vault::{ObjectKind, Vault};

use super::Version;
use crate::error::AppError;
use crate::load::{self, Object, Read};
use crate::session::Unlocked;
use crate::sync::peek;

/// The sync state of a pin version: `Gone` for a marker, `Live` for a pin, `Sealed` when this
/// version cannot read it, `Unreadable` when it is damaged.
pub(crate) fn content(vault: &Vault, object: Object, sealed: &[u8]) -> Content {
    match peek::open_theirs(vault, object, sealed) {
        Ok(Some(plain)) => match load::parse::<PinRecord>(&plain) {
            Some((PinRecord::Gone(_), _)) => Content::Gone,
            Some((PinRecord::Live(_), _)) => Content::Live,
            None => Content::Sealed,
        },
        Ok(None) => Content::Unreadable,
        Err(_) => Content::Sealed,
    }
}

/// Makes sure a copy on disk holds the pin `record` says, if it is live, unless `instead` says
/// the same pin, or the version was dealt with: its copy was removed or saved by the writer, or
/// `record` is an untouched copy that was. Answers the copy, and whether it is new.
///
/// # Errors
/// [`SyncError::Conflict`] if a copy was made but its file is gone or unreadable.
pub(super) fn keep(
    open: &mut Unlocked,
    (object, lineage): (Object, &Lineage),
    record: PinRecord,
    instead: &Version,
    now: Timestamp,
) -> Result<Option<(Object, bool)>, AppError> {
    let PinRecord::Live(pin) = record else {
        return Ok(None);
    };
    if matches!(instead, Version::Pin(PinRecord::Live(other)) if same_edit(&pin, other)) {
        return Ok(None);
    }
    if pin.conflict && decided(instead) {
        return Ok(None);
    }
    let pin = Pin {
        of: Some(PinId::from_bytes(object.id)),
        ..*pin
    };
    let missing = || SyncError::Conflict("a conflict copy is missing".to_owned());
    for attempt in 0..=u32::MAX {
        let id = object
            .copy_id(lineage, attempt)
            .ok_or(AppError::Malformed)?;
        let copy = Object {
            kind: ObjectKind::Pin,
            id: *id.as_bytes(),
        };
        match load::read::<PinRecord>(open.vault(), copy) {
            Read::Found((PinRecord::Live(held), _)) if same_edit(&held, &pin) => {
                return Ok(Some((copy, false)));
            },
            Read::Found((PinRecord::Gone(_), _)) => return Ok(None),
            Read::Found((PinRecord::Live(held), _)) if !held.conflict => return Ok(None),
            Read::Found(_) | Read::Newer => {},
            Read::Absent => {
                if !open.workspace.pins().add_copy(id, pin, now)? {
                    return Err(missing().into());
                }
                log::info!("sync kept a pin version as a conflict copy");
                return Ok(Some((copy, true)));
            },
            Read::Unreadable => return Err(missing().into()),
        }
    }
    Err(missing().into())
}

/// Whether the winner is the writer's own word on a copy: its removal, or a save of it.
const fn decided(winner: &Version) -> bool {
    matches!(winner, Version::Pin(PinRecord::Gone(_)))
        || matches!(winner, Version::Pin(PinRecord::Live(pin)) if !pin.conflict)
}

/// Whether two pins say the same thing: the same map, page, position, label and keys this
/// build does not know. A copy is made for any other difference, so nothing is dropped.
fn same_edit(a: &Pin, b: &Pin) -> bool {
    a.map == b.map
        && a.page == b.page
        && a.x == b.x
        && a.y == b.y
        && a.label == b.label
        && a.extra == b.extra
}
