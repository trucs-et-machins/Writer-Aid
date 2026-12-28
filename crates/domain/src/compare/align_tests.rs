use proptest::prelude::*;

use super::{Budget, align};

fn free(a: &[u32], b: &[u32]) -> Vec<(usize, usize)> {
    align(a, b, &mut Budget::default())
}

fn valid(a: &[u32], b: &[u32], found: &[(usize, usize)]) -> bool {
    let equal = found
        .iter()
        .all(|(i, j)| a.get(*i).is_some() && a.get(*i) == b.get(*j));
    let rising = found
        .iter()
        .zip(found.iter().skip(1))
        .all(|(one, next)| one.0 < next.0 && one.1 < next.1);
    equal && rising
}

#[test]
fn finds_the_longest_common_list() {
    assert_eq!(free(&[1, 2, 3, 4], &[1, 9, 3, 4]), [(0, 0), (2, 2), (3, 3)]);
    assert_eq!(free(&[7, 1, 2, 3], &[1, 2, 7, 3]), [(1, 0), (2, 1), (3, 3)]);
    assert!(free(&[], &[1]).is_empty() && free(&[1], &[2]).is_empty());
}

#[test]
fn without_a_table_what_stands_once_still_holds_the_rest_in_place() {
    let a: Vec<u32> = (0..3_000)
        .map(|i| i % 50 + 10_000 * (i % 7 / 6) * i)
        .collect();
    let mut b = a.clone();
    b.swap(1_000, 2_000);
    b.insert(500, 77);
    let found = align(&a, &b, &mut Budget::of(100_000));
    assert!(valid(&a, &b, &found));
    assert!(found.len() > 2_900, "{} of 3000", found.len());
}

#[test]
fn an_empty_budget_answers_only_the_shared_ends() {
    let found = align(&[1, 2, 3, 4], &[1, 3, 2, 4], &mut Budget::of(0));
    assert_eq!(found, [(0, 0), (3, 3)]);
}

proptest! {
    #[test]
    fn pairs_are_equal_and_rising(
        a in prop::collection::vec(0_u32..6, 0..40),
        b in prop::collection::vec(0_u32..6, 0..40),
        work in 0_usize..2_000,
    ) {
        let found = align(&a, &b, &mut Budget::of(work));
        prop_assert!(valid(&a, &b, &found));
        let best = free(&a, &b);
        prop_assert!(valid(&a, &b, &best) && best.len() >= found.len());
        prop_assert_eq!(best.len(), free(&b, &a).len(), "either way round");
    }
}
