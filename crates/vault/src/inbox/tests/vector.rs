//! The fixed sealed-capture vector, listed in `docs/architecture/vault-test-vectors.md`.
//! It is reproduced by an independent Python script written from ADR 0030.

use sha2::{Digest as _, Sha256};
use wa_domain::VaultId;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::format::Format;
use crate::header::Profile;
use crate::hex;
use crate::inbox::InboxKey;
use crate::keys::MasterKey;

const VAULT: [u8; 16] = [0xAA; 16];
const EPHEMERAL: [u8; 32] = [0x55; 32];
const CAPTURE: [u8; 16] = [0xBB; 16];
const PAYLOAD: &[u8] = b"Call me Ishmael.";

const RECIPIENT: &str = "7577b87488462a447f161816509c8ef7cd7600de36533e20f49cf4a9123f4c54";
const HEADER: &str = "5741533102aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb38ab664bd86f77d7e66bdd9ae0792913a94fd8b33a1260027e4b46c1f4884c67";
const LENGTH: usize = 4181;
const TAG: &str = "d6b65dba63fbcd45acb17076b829cbb2";
const SHA256: &str = "42ddb1eb7d03c818e299af240833de9589ce7840e285756025c469dcee2aff55";

/// The vault key `00 01 … 1f`, the same as `vectors.rs`.
fn master() -> MasterKey {
    let mut bytes = [0_u8; 32];
    for (byte, value) in bytes.iter_mut().zip(0_u8..) {
        *byte = value;
    }
    MasterKey::from_bytes(&bytes)
}

#[test]
fn sealed_capture_vector() {
    let secret = master()
        .inbox_secret(Format::V2, &VaultId::from_bytes(VAULT), Profile::Synthetic)
        .unwrap();
    let public = PublicKey::from(&StaticSecret::from(*secret)).to_bytes();
    assert_eq!(hex::encode(&public), RECIPIENT, "recipient public key");
    let mut binding = [VAULT[0]; 17];
    binding[0] = Profile::Synthetic.byte();
    binding[1..].copy_from_slice(&VAULT);
    let key = InboxKey {
        vault: binding,
        public,
    };
    let sealed = key.seal_with(&EPHEMERAL, &CAPTURE, PAYLOAD).unwrap();
    assert_eq!(sealed.len(), LENGTH, "69 + 4096 + 16 bytes");
    assert_eq!(hex::encode(&sealed[..69]), HEADER, "header, also the AAD");
    assert_eq!(hex::encode(&sealed[LENGTH - 16..]), TAG, "Poly1305 tag");
    assert_eq!(
        hex::encode(&Sha256::digest(&sealed)),
        SHA256,
        "whole capture"
    );
}
