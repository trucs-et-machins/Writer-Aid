//! Sealing with the public key alone, opening with the vault. Split by subject.

mod forged;
mod generations;
mod low_order;
mod props;
mod roundtrip;
mod tamper;
mod vector;

use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::{InboxKey, open_inbox};
use crate::{KdfParams, Profile, Vault, VaultError};

const PASS: &str = "synthetic test passphrase only";

fn pass() -> SecretString {
    SecretString::from(PASS)
}

/// A synthetic vault in `dir`, cheap to create.
fn vault(dir: &Path) -> Vault {
    Vault::create(dir, &pass(), Profile::Synthetic, KdfParams::fast_insecure())
        .unwrap()
        .0
}

fn page(byte: u8) -> PageId {
    PageId::from_bytes([byte; 16])
}

/// Seals `text` as capture `byte` with the vault's public key.
fn sealed_text(key: &InboxKey, byte: u8, text: &[u8]) -> Vec<u8> {
    key.seal(&page(byte), text).unwrap()
}

/// Whether `sealed` opens in `vault` as capture `byte`, or why not.
fn opens(vault: &Vault, byte: u8, sealed: &[u8]) -> Result<Vec<u8>, VaultError> {
    open_inbox(vault, &page(byte), sealed).map(|plain| plain.to_vec())
}
