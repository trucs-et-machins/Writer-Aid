//! Property: any payload up to 20 000 bytes seals and opens to itself, under its own id only.

use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, any, prop_assert, prop_assert_eq, proptest};
use wa_domain::PageId;

use super::{opens, vault};
use crate::inbox::InboxKey;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_payload_round_trips(payload in vec(any::<u8>(), 0..20_000)) {
        let dir = tempfile::tempdir().unwrap();
        let vault = vault(dir.path());
        let key = InboxKey::of(&vault).unwrap();
        let id = PageId::random().unwrap();
        let sealed = key.seal(&id, &payload).unwrap();
        prop_assert_eq!(crate::open_inbox(&vault, &id, &sealed).unwrap().to_vec(), payload);
        let other = PageId::from_bytes([id.as_bytes()[0] ^ 1; 16]);
        prop_assert!(crate::open_inbox(&vault, &other, &sealed).is_err());
    }
}

#[test]
fn an_empty_payload_is_a_property_case_too() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let sealed = InboxKey::of(&vault)
        .unwrap()
        .seal(&PageId::from_bytes([1; 16]), b"")
        .unwrap();
    assert_eq!(opens(&vault, 1, &sealed).unwrap(), Vec::<u8>::new());
}
