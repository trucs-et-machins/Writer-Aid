//! Fixed format 3 vectors, listed in `docs/architecture/vault-test-vectors-v3.md`. The values
//! were computed by the second implementation in `crates/vault/vectors/`, not by this code.

use secrecy::SecretString;
use sha2::{Digest as _, Sha256};
use wa_domain::VaultId;

use super::{KEK, PASSPHRASE, VAULT, master};
use crate::envelope::{self, Address, ObjectKind};
use crate::format::Format;
use crate::header::{Header, Profile, v3};
use crate::hex;
use crate::kdf::KdfParams;
use crate::keyslot::{self, Keyslot};

const OBJECTS_KEY: &str = "2eb02884be6140ceb2cc3af5238b31ceaa38b25c6759d76f5d1155776d0b2854";
const KEY_CHECK: &str = "cad2f2ce852260d5db3cf161bf9610c4";
const WRAPPED_KEY: &str = "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d6894238b8f6fc2eda1cac8ec141de1ccadb079";
const RETIRED_ID: &str = "9ae81c503b529b2256b8759eddb8fef2";
const RETIRED_TAG: &str = "76177c467730bf31ee7f36279b11316c";
const PREVIOUS_WRAP_KEY: &str = "fd3d006deefcb38a031b72445262116599c5f29332a195410c56503a7886d7e3";

/// Kind, object id byte, nonce byte, tag and SHA-256 of each envelope.
const ENVELOPES: [(ObjectKind, u8, u8, &str, &str); 4] = [
    (
        ObjectKind::Page,
        0xBB,
        0x33,
        "263253c4bb22f31c68588f260905a553",
        "0e08a9767584c276f1e5c95818bcd8937d19005dbed10b6e22a4fbe3caae2e4d",
    ),
    (
        ObjectKind::Attachment,
        0xCC,
        0x44,
        "1c3d755f87ee7157d01d1977a159c5b9",
        "f1e25287a8c089a5d575712010697d69e732d1f9a973795329988620690bdcd1",
    ),
    (
        ObjectKind::Blob,
        0xDD,
        0x44,
        "20232a4e858b3df7a70e6b2931d0b92c",
        "3929aeed46a4080d27a031f6fe767e3e6868241ec5374164e891ed4147b87af0",
    ),
    (
        ObjectKind::Pin,
        0xEE,
        0x44,
        "2409df3c832809977fffbcdbc046ae9f",
        "16857674a99245a3b763a976e672aee766282f1e4a764298207c648296c872ba",
    ),
];

/// A format 3 header holding the slot above and one older, format 2 key.
const HEADER: &str = r#"{
  "format": 3,
  "vault_id": "5anananananananananananana",
  "profile": "synthetic",
  "created_ms": 1795824000000,
  "key_check": "cad2f2ce852260d5db3cf161bf9610c4",
  "keyslots": [
    {
      "type": "passphrase",
      "kdf": {
        "algorithm": "argon2id",
        "version": 19,
        "memory_kib": 256,
        "iterations": 1,
        "lanes": 1,
        "salt": "11111111111111111111111111111111"
      },
      "nonce": "222222222222222222222222222222222222222222222222",
      "wrapped_key": "973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d6894238b8f6fc2eda1cac8ec141de1ccadb079"
    }
  ],
  "previous_keys": [
    {
      "format": 2,
      "vault_id": "4sk6csk6csk6csk6csk6csk6cs",
      "key_check": "d4c064848453a680bb917c8f54f8d3b3",
      "nonce": "555555555555555555555555555555555555555555555555",
      "wrapped_key": "185cbcacd98c76e2ecff4cc7c899fdb10d8a138e1b52cfe35dfa4c13a88084442c7b9c1b6cd4453cd88591d88c58f699"
    }
  ]
}"#;

fn vault() -> VaultId {
    VaultId::from_bytes(VAULT)
}

fn slot() -> Keyslot {
    let binding = keyslot::binding_in(Format::V3, &vault(), Profile::Synthetic);
    let pass = SecretString::from(PASSPHRASE);
    let chosen = ([0x11; 16], [0x22; 24]);
    Keyslot::wrap_with(
        &master(),
        &pass,
        KdfParams::fast_insecure(),
        &binding,
        chosen,
    )
    .unwrap()
}

#[test]
fn subkeys_and_key_check() {
    let objects = master().object_key_in(Format::V3, &vault(), Profile::Synthetic);
    assert_eq!(
        hex::encode(objects.unwrap().as_bytes()),
        OBJECTS_KEY,
        "objects subkey"
    );
    let check = master().key_check_in(Format::V3, &vault(), Profile::Synthetic);
    assert_eq!(hex::encode(&check.unwrap()), KEY_CHECK, "key_check");
}

#[test]
fn passphrase_keyslot_and_tombstone() {
    let kek = KdfParams::fast_insecure().derive(PASSPHRASE.as_bytes(), &[0x11; 16]);
    assert_eq!(
        hex::encode(kek.unwrap().as_slice()),
        KEK,
        "the KEK of format 2"
    );
    let slot = slot();
    let json = serde_json::to_value(&slot).unwrap();
    assert_eq!(json["wrapped_key"], WRAPPED_KEY, "wrapped vault key");
    assert_eq!(hex::encode(&slot.id()), RETIRED_ID, "slot id");
    let tag = master().retire_tag(&vault(), Profile::Synthetic, &slot.id());
    assert_eq!(hex::encode(&tag.unwrap()), RETIRED_TAG, "tombstone tag");
}

#[test]
fn envelopes() {
    let key = master()
        .object_key_in(Format::V3, &vault(), Profile::Synthetic)
        .unwrap();
    for (kind, object, nonce, tag, digest) in ENVELOPES {
        let address = Address {
            kind,
            vault: VAULT,
            object: [object; 16],
        };
        let sealed =
            envelope::seal_with_nonce(&key, &address, &[nonce; 24], b"Call me Ishmael.").unwrap();
        assert_eq!(sealed.len(), 4173, "61 + 4096 + 16 bytes");
        assert_eq!(&sealed[..4], b"WAV3", "magic");
        assert_eq!(hex::encode(&sealed[sealed.len() - 16..]), tag, "tag");
        assert_eq!(hex::encode(&Sha256::digest(&sealed)), digest, "envelope");
        let opened = envelope::open(&key, &address, &sealed).unwrap();
        assert_eq!(opened.as_slice(), b"Call me Ishmael.", "payload");
    }
}

#[test]
fn previous_key_wrap() {
    let wrap_key = master().previous_wrap_key(&vault(), Profile::Synthetic);
    assert_eq!(
        hex::encode(wrap_key.unwrap().as_slice()),
        PREVIOUS_WRAP_KEY,
        "wrapping subkey"
    );
    let header = Header::parse_in(HEADER.as_bytes(), Format::V3).unwrap();
    let kept = &v3::previous_keys(&header)[0];
    let (older, _) = kept.unwrap(&master(), &header).unwrap();
    let expected: Vec<u8> = (32..64).collect();
    assert_eq!(older.as_bytes().as_slice(), expected, "the older vault key");
}
