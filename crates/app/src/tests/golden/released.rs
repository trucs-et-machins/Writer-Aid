//! The check that every released fixture is pinned in `RELEASED` (see `golden.rs`).

use std::collections::BTreeMap;

use wa_sync::content_hash;

use super::{RELEASED, fixtures, manifest_text};

#[test]
fn every_released_fixture_is_pinned_in_code() {
    let text = manifest_text();
    let mut found = BTreeMap::new();
    for name in fixtures() {
        let lines = text
            .lines()
            .filter(|line| line.contains(&format!("  {name}/")));
        let joined = lines.fold(String::new(), |mut all, line| {
            all.push_str(line);
            all.push('\n');
            all
        });
        found.insert(name, content_hash(joined.as_bytes()));
    }
    let pinned = RELEASED.map(|(name, hash)| (name.to_owned(), hash.to_owned()));
    assert_eq!(
        found,
        BTreeMap::from(pinned),
        "a fixture changed, or is not pinned"
    );
}
