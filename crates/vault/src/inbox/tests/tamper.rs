//! Every altered, cut or extended capture is refused as damaged, never a panic.

use wa_domain::PageId;

use super::{opens, sealed_text, vault};
use crate::VaultError;
use crate::inbox::InboxKey;

const MAGIC: usize = 0;
const PROFILE: usize = 4;
const VAULT_ID: usize = 5;
const CAPTURE_ID: usize = 21;
const EPHEMERAL: usize = 37;
const HEADER_END: usize = 69;

/// A short capture of "an idea" in capture 7 of a fresh vault, with the vault.
fn short_capture() -> (crate::Vault, Vec<u8>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let sealed = sealed_text(&key, 7, b"an idea");
    (vault, sealed, dir)
}

fn refused(vault: &crate::Vault, byte: u8, sealed: &[u8]) -> bool {
    matches!(opens(vault, byte, sealed), Err(VaultError::Damaged))
}

#[test]
fn every_header_field_altered_is_refused() {
    let (vault, sealed, _dir) = short_capture();
    assert!(
        opens(&vault, 7, &sealed).is_ok(),
        "the untouched capture opens"
    );
    let mut magic = sealed.clone();
    magic[MAGIC..PROFILE].copy_from_slice(b"WAS2");
    assert!(refused(&vault, 7, &magic), "magic");
    for profile in [0_u8, 1, 3] {
        let mut changed = sealed.clone();
        changed[PROFILE] = profile;
        assert!(refused(&vault, 7, &changed), "profile byte {profile}");
    }
    for field in [
        (VAULT_ID, CAPTURE_ID),
        (CAPTURE_ID, EPHEMERAL),
        (EPHEMERAL, HEADER_END),
    ] {
        let mut changed = sealed.clone();
        changed[field.0] ^= 0x01;
        assert!(
            refused(&vault, 7, &changed),
            "first byte of field at {}",
            field.0
        );
        let mut last = sealed.clone();
        last[field.1 - 1] ^= 0x80;
        assert!(
            refused(&vault, 7, &last),
            "last byte of field ending at {}",
            field.1
        );
    }
}

#[test]
fn an_ephemeral_key_of_another_capture_is_refused() {
    let (vault, sealed, _dir) = short_capture();
    let other = {
        let key = InboxKey::of(&vault).unwrap();
        sealed_text(&key, 7, b"an idea")
    };
    let mut swapped = sealed;
    swapped[EPHEMERAL..HEADER_END].copy_from_slice(&other[EPHEMERAL..HEADER_END]);
    assert!(refused(&vault, 7, &swapped), "another ephemeral key");
}

#[test]
fn every_byte_flipped_one_at_a_time_is_refused() {
    let (vault, sealed, _dir) = short_capture();
    for index in 0..sealed.len() {
        let mut changed = sealed.clone();
        changed[index] ^= 0xFF;
        assert!(refused(&vault, 7, &changed), "byte {index}");
    }
}

#[test]
fn truncation_at_every_length_is_refused() {
    let (vault, sealed, _dir) = short_capture();
    for len in 0..sealed.len() {
        assert!(refused(&vault, 7, &sealed[..len]), "length {len}");
    }
    for boundary in [4, 37, 68, 69, 85] {
        assert!(
            refused(&vault, 7, &sealed[..boundary]),
            "boundary {boundary}"
        );
    }
}

#[test]
fn extra_trailing_bytes_are_refused() {
    let (vault, sealed, _dir) = short_capture();
    for extra in [1_usize, 15, 16, 17, 4096] {
        let mut longer = sealed.clone();
        longer.extend(std::iter::repeat_n(0_u8, extra));
        assert!(refused(&vault, 7, &longer), "{extra} extra bytes");
        let mut repeated = sealed.clone();
        repeated.extend_from_slice(&sealed[..extra.min(sealed.len())]);
        assert!(refused(&vault, 7, &repeated), "{extra} copied bytes");
    }
}

#[test]
fn empty_and_garbage_input_is_refused() {
    let (vault, _sealed, _dir) = short_capture();
    assert!(refused(&vault, 7, &[]), "empty");
    assert!(refused(&vault, 7, &[0x57; 5000]), "garbage");
}

#[test]
fn a_capture_renamed_to_another_id_is_refused() {
    let (vault, sealed, _dir) = short_capture();
    let renamed = PageId::from_bytes([9; 16]);
    let mut moved = sealed;
    moved[CAPTURE_ID..EPHEMERAL].copy_from_slice(renamed.as_bytes());
    assert!(
        refused(&vault, 9, &moved),
        "the header names the new id but the tag does not"
    );
}
