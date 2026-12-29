//! What a stranger with the public key, but not this app, could seal or claim.

use x25519_dalek::{PublicKey, StaticSecret};

use super::{InboxKey, opens, page, vault};
use crate::VaultError;
use crate::header::Header;
use crate::inbox::{MAGIC, message_key};
use crate::vault::rekey::master_of;
use crate::{keys, padding};

/// Seals like [`InboxKey::seal`], but with no limit on the payload.
fn forged(key: &InboxKey, byte: u8, payload: &[u8]) -> Vec<u8> {
    let secret = StaticSecret::from([0x33; 32]);
    let mut header = [MAGIC.as_slice(), &key.vault, page(byte).as_bytes()].concat();
    header.extend_from_slice(PublicKey::from(&secret).as_bytes());
    let shared = secret.diffie_hellman(&PublicKey::from(key.public));
    let (cipher_key, nonce) = message_key(&shared, &header, &key.public).unwrap();
    let length = u32::try_from(payload.len()).unwrap();
    let mut body = [&length.to_le_bytes(), payload].concat();
    body.resize(padding::padded_len(payload.len()).unwrap(), 0);
    let tag = chacha20poly1305::aead::AeadInOut::encrypt_inout_detached(
        &keys::cipher(&cipher_key),
        (&nonce).into(),
        &header,
        body.as_mut_slice().into(),
    )
    .unwrap();
    [header.as_slice(), &body, &tag].concat()
}

#[test]
fn a_well_sealed_capture_of_five_mib_is_refused_for_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let key = InboxKey::of(&vault).unwrap();
    let small = forged(&key, 1, b"an idea");
    assert_eq!(opens(&vault, 1, &small).unwrap(), b"an idea", "well sealed");
    let large = forged(&key, 1, &vec![1; 5 << 20]);
    assert!(
        matches!(opens(&vault, 1, &large), Err(VaultError::Damaged)),
        "far above the 4 MiB a capture holds"
    );
}

#[test]
fn an_inbox_key_is_for_its_own_vault_and_profile_only() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ours, other) = (vault(here.path()), vault(there.path()));
    let key = InboxKey::of(&ours).unwrap();
    let ours = crate::Vault::read_header(ours.dir()).unwrap();
    let other = crate::Vault::read_header(other.dir()).unwrap();
    let text = String::from_utf8(ours.to_json().unwrap()).unwrap();
    let real = Header::parse(text.replace("\"synthetic\"", "\"real\"").as_bytes()).unwrap();
    assert!(key.is_for(&ours), "its own");
    assert!(!key.is_for(&other), "another vault");
    assert!(!key.is_for(&real), "the same id with another profile");
}

#[test]
fn an_inbox_key_comes_from_the_secret_vault_key_and_not_from_the_public_id_alone() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let (format, id, profile) = (vault.format(), vault.vault_id(), vault.profile());
    let public_of = |master: &keys::MasterKey| {
        let secret = master.inbox_secret(format, &id, profile).unwrap();
        PublicKey::from(&StaticSecret::from(*secret)).to_bytes()
    };
    let shown = InboxKey::of(&vault).unwrap().public;
    assert_eq!(shown, public_of(master_of(&vault)), "of its vault key");
    let guessed = keys::MasterKey::from_bytes(&[0; 32]);
    assert_ne!(shown, public_of(&guessed), "the id does not give it away");
}
