//! Public keys of small order add no secret: refused when sealing and when opening.

use super::{opens, sealed_text, vault};
use crate::VaultError;
use crate::hex;
use crate::inbox::{INBOX_KEY_LEN, InboxKey};

/// X25519 u-coordinates of small order, and the non-canonical encodings of 0 and 1.
fn low_order_points() -> Vec<[u8; 32]> {
    [
        "0000000000000000000000000000000000000000000000000000000000000000",
        "0100000000000000000000000000000000000000000000000000000000000000",
        "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
        "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ]
    .iter()
    .map(|text| hex::decode::<32>(text).unwrap())
    .collect()
}

#[test]
fn a_low_order_recipient_key_is_refused_when_sealing() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let real = InboxKey::of(&vault).unwrap().to_bytes();
    for point in low_order_points() {
        let mut bytes = real.clone();
        bytes[INBOX_KEY_LEN - 32..].copy_from_slice(&point);
        let key = InboxKey::from_bytes(&bytes).unwrap();
        let sealed = key.seal(&super::page(1), b"text");
        assert!(
            matches!(sealed, Err(VaultError::Damaged)),
            "recipient {}",
            hex::encode(&point)
        );
    }
}

#[test]
fn a_low_order_ephemeral_key_is_refused_when_opening() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let sealed = sealed_text(&key, 1, b"text");
    for point in low_order_points() {
        let mut forged = sealed.clone();
        forged[37..69].copy_from_slice(&point);
        assert!(
            matches!(opens(&vault, 1, &forged), Err(VaultError::Damaged)),
            "ephemeral {}",
            hex::encode(&point)
        );
    }
    assert!(
        opens(&vault, 1, &sealed).is_ok(),
        "the genuine key still opens"
    );
}
