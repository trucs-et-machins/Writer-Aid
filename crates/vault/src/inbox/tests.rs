//! Sealing with the public key alone, opening with the vault.

use secrecy::SecretString;
use wa_domain::PageId;

use super::{InboxKey, open_inbox};
use crate::{KdfParams, Profile, Vault, VaultError};

fn vault(dir: &std::path::Path) -> Vault {
    let pass = SecretString::from("synthetic test passphrase only");
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .unwrap()
        .0
}

#[test]
fn a_capture_sealed_with_the_stored_key_opens_in_its_vault_only() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ours, other) = (vault(here.path()), vault(there.path()));
    let stored = InboxKey::of(&ours).unwrap().to_bytes();
    assert_eq!(stored.len(), super::INBOX_KEY_LEN, "fixed length");
    let key = InboxKey::from_bytes(&stored).unwrap();
    let id = PageId::from_bytes([7; 16]);
    let sealed = key.seal(&id, b"an idea").unwrap();
    assert_eq!(
        open_inbox(&ours, &id, &sealed).unwrap().as_slice(),
        b"an idea"
    );
    assert!(
        matches!(open_inbox(&other, &id, &sealed), Err(VaultError::Damaged)),
        "another vault"
    );
    let renamed = PageId::from_bytes([8; 16]);
    assert!(
        matches!(
            open_inbox(&ours, &renamed, &sealed),
            Err(VaultError::Damaged)
        ),
        "another id"
    );
}
