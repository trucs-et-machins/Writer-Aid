use super::{Mention, find_mentions};

#[test]
fn names_touching_a_link_are_mentions_and_names_inside_are_not() {
    let found = find_mentions("Iris[[Iris]]Iris", &["Iris".to_owned()]);
    let expected = [(0, 4), (12, 16)].map(|(start, end)| Mention {
        start,
        end,
        name: 0,
    });
    assert_eq!(found, expected);
}
