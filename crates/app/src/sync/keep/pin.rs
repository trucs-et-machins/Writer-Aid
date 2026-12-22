//! What a pin record is for the sync (ADR 0029). A marker is a removal and a live pin is a
//! live one; a record this version cannot read is left to the key holder.

use wa_domain::PinRecord;
use wa_sync::Content;
use wa_vault::Vault;

use crate::load::{self, Object};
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
