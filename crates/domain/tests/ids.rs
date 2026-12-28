//! Ids as other crates use them: shown in messages, and as keys of hash tables.

#[cfg(test)]
mod tests {
    use core::hash::{BuildHasher, BuildHasherDefault};
    use std::collections::BTreeSet;
    use std::hash::DefaultHasher;

    use wa_domain::PageId;

    #[test]
    fn a_debugged_id_shows_its_text() {
        let id = PageId::from_bytes([0xAB; 16]);
        assert_eq!(format!("{id:?}"), format!("Id({id})"));
    }

    #[test]
    fn different_ids_spread_over_a_hash_table() {
        let hasher = BuildHasherDefault::<DefaultHasher>::default();
        let distinct: BTreeSet<u64> = (0..100_u8)
            .map(|number| hasher.hash_one(PageId::from_bytes([number; 16])))
            .collect();
        assert_eq!(distinct.len(), 100, "one hash each");
    }
}
