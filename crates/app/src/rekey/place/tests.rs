use std::path::Path;

use wa_sync::{FORMAT3_DIR, MemoryRemote};
use wa_vault::{HEADER_FILE, Header, KdfParams, Profile, SecretString, Vault, rekey};

use super::{LOST, keep_stub_of};
use crate::paths::Slot;
use crate::sync::rekeyed::generation;

const PASS: &str = "synthetic passphrase for the stub checks";

/// `old` re-keyed into `dir`: the new vault, its header and the header's bytes.
fn next(old: &Vault, dir: &Path) -> (Vault, Header, Vec<u8>) {
    let pass = SecretString::from(PASS);
    let (new, _words) = rekey(old, dir, &pass, KdfParams::fast_insecure()).unwrap();
    let header = Vault::read_header(dir).unwrap();
    (new, header, std::fs::read(dir.join(HEADER_FILE)).unwrap())
}

#[test]
fn a_stub_that_leads_past_the_vault_in_use_is_never_taken_as_kept() {
    let scratch = tempfile::tempdir().unwrap();
    let pass = SecretString::from(PASS);
    let fast = KdfParams::fast_insecure();
    let v2 = Vault::create(&scratch.path().join("v2"), &pass, Profile::Synthetic, fast);
    let (first, first_header, _bytes) = next(&v2.unwrap().0, &scratch.path().join("a"));
    let (_ours, ours, ours_bytes) = next(&first, &scratch.path().join("b"));
    let (_rival, rival, rival_bytes) = next(&first, &scratch.path().join("c"));
    let mut place = MemoryRemote::default();
    for (header, bytes) in [(&ours, &ours_bytes), (&rival, &rival_bytes)] {
        let path = format!(
            "{FORMAT3_DIR}/{}/{HEADER_FILE}",
            generation(header.vault_id())
        );
        place.store(&path, bytes);
    }
    let to = |next: &Header| wa_vault::moved_stub_onward(&first_header, next.vault_id()).unwrap();
    let root = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    let now = Slot::Later(ours.vault_id());
    place.store(&root, &to(&ours));
    let kept = keep_stub_of(&mut place, (&Slot::V3, &first_header), (&now, &ours));
    assert!(!kept.unwrap(), "the stub leads here: nothing to write");
    place.store(&root, &to(&rival));
    let lost = keep_stub_of(&mut place, (&Slot::V3, &first_header), (&now, &ours));
    let err = lost.unwrap_err().to_string();
    assert!(err.ends_with(LOST), "{err}");
    assert_eq!(
        place.snapshot()[&root],
        to(&rival),
        "the winner's stub stays"
    );
}
