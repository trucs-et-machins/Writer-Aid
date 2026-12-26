//! Entry points for the `cargo fuzz` targets in `crates/vault/fuzz`; built only with `--cfg fuzzing`.

use wa_domain::{PageId, VaultId};

use crate::envelope::{self, Address, ObjectKind};
use crate::header::{Header, Profile};
use crate::keys::MasterKey;
use crate::padding::MAX_PAYLOAD;
use crate::{INBOX_CONTENT_MAX, InboxKey, Vault};

const KINDS: [ObjectKind; 8] = [
    ObjectKind::Page,
    ObjectKind::Snapshot,
    ObjectKind::Device,
    ObjectKind::Secret,
    ObjectKind::Relation,
    ObjectKind::Attachment,
    ObjectKind::Blob,
    ObjectKind::Pin,
];

/// Opens `data` as every kind of envelope, then seals it, opens it back and flips one bit.
///
/// Returns `false` when an invariant breaks: bytes open as two kinds, a round trip
/// changes the payload, or a flipped bit goes unnoticed.
pub fn open_envelope(data: &[u8]) -> bool {
    let vault = [1; 16];
    let Ok(key) =
        MasterKey::from_bytes(&[7; 32]).object_key(&VaultId::from_bytes(vault), Profile::Synthetic)
    else {
        return false;
    };
    let address = |kind| Address {
        kind,
        vault,
        object: [2; 16],
    };
    let opened = KINDS
        .into_iter()
        .filter(|kind| envelope::open(&key, &address(*kind), data).is_ok());
    if opened.count() > 1 {
        return false;
    }
    let page = address(ObjectKind::Page);
    let Ok(mut sealed) = envelope::seal(&key, &page, data) else {
        return data.len() > MAX_PAYLOAD;
    };
    if !envelope::open(&key, &page, &sealed).is_ok_and(|plain| plain.as_slice() == data) {
        return false;
    }
    let seed = data.iter().fold(data.len(), |acc, byte| {
        acc.wrapping_mul(31) ^ usize::from(*byte)
    });
    let position = seed % (sealed.len() * 8);
    if let Some(byte) = sealed.get_mut(position / 8) {
        *byte ^= 1 << (position % 8);
    }
    envelope::open(&key, &page, &sealed).is_err()
}

/// Parses `data` as `vault.json`; whatever parses must survive a write and a re-parse.
pub fn parse_header(data: &[u8]) -> bool {
    Header::parse(data).map_or(true, |header| {
        header
            .to_json()
            .ok()
            .and_then(|json| Header::parse(&json).ok())
            == Some(header)
    })
}

thread_local! {
    static INBOX_VAULT: Option<Vault> = crate::vault::peek::synthetic_unlocked();
}

/// Opens `data` as a sealed capture, then seals it, opens it back and flips one bit.
///
/// Returns `false` when an invariant breaks: arbitrary bytes open, a round trip changes the
/// payload, or a flipped bit goes unnoticed.
pub fn open_inbox(data: &[u8]) -> bool {
    INBOX_VAULT.with(|slot| {
        let Some(vault) = slot.as_ref() else {
            return false;
        };
        let Ok(key) = InboxKey::of(vault) else {
            return false;
        };
        let id = PageId::from_bytes([2; 16]);
        if crate::open_inbox(vault, &id, data).is_ok() {
            return false;
        }
        let Ok(mut sealed) = key.seal(&id, data) else {
            return data.len() > INBOX_CONTENT_MAX;
        };
        if !crate::open_inbox(vault, &id, &sealed).is_ok_and(|plain| plain.as_slice() == data) {
            return false;
        }
        let seed = data.iter().fold(data.len(), |acc, byte| {
            acc.wrapping_mul(31) ^ usize::from(*byte)
        });
        let position = seed % (sealed.len() * 8);
        if let Some(byte) = sealed.get_mut(position / 8) {
            *byte ^= 1 << (position % 8);
        }
        crate::open_inbox(vault, &id, &sealed).is_err()
    })
}
