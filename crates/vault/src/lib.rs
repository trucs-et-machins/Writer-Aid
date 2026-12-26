//! Encrypted on-disk vault for Writer Aid.
//!
//! A vault is a folder: a plain `vault.json` header with passphrase keyslots, and one
//! encrypted, padded envelope per object in `pages/`, `snapshots/` and `devices/`.
//! One random vault key encrypts everything; the passphrase (Argon2id) and the
//! 24-word [`RecoveryPhrase`] both lead back to it. Decrypted bytes exist only in RAM.
//! The byte format is specified in `docs/architecture/vault-format.md`.
//!
//! Read `AGENTS.md` next to this crate before changing anything.

mod envelope;
mod error;
mod format;
pub mod fsx;
#[cfg(fuzzing)]
pub mod fuzzing;
mod header;
mod hex;
mod inbox;
mod kdf;
mod keys;
mod keyslot;
mod layout;
mod padding;
mod recovery;
mod survey;
mod vault;
#[cfg(test)]
mod vectors;

pub use envelope::size::envelope_max;
pub use envelope::{ObjectKind, is_other_format};
pub use error::VaultError;
pub use format::Format;
pub use header::join::{merge_header, rolled_back, widened};
pub use header::merge::{HeaderMerge, merge_headers, same_vault};
pub use header::v3::Moved;
pub use header::{Header, Profile};
pub use inbox::{INBOX_CONTENT_MAX, INBOX_KEY_LEN, INBOX_SEALED_MAX, InboxKey, open_inbox};
pub use kdf::KdfParams;
pub use layout::HEADER_FILE;
pub use padding::MAX_PAYLOAD;
pub use recovery::RecoveryPhrase;
pub use secrecy::SecretString;
pub use survey::{has_foreign_objects, has_objects, named_vault};
pub use vault::Vault;
pub use vault::blob::{empty_blob, write_new_object};
pub use vault::device::{
    DeviceSecret, DeviceSlot, SEALED_LEN, device_slot, header_stamp, unlock_with_device,
};
pub use vault::peek::open_object;
pub use vault::peek::seal_object;
pub use vault::rekey::{
    Rekeyed, Skipped, moved_stub, moved_stub_of, moved_stub_onward, open_previous, recovery_phrase,
    rekey, rekey_report,
};
pub use vault::stored::{has_stored, read_kept, read_stored, stored_ids};
pub use zeroize::Zeroizing;
