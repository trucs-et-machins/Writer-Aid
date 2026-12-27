//! What is a card, what a heading, and where cards go.

use wa_api::{MovePage, PageSummary, TreeNode};
use wa_domain::{KindKey, PageId, Timestamp};

use super::{Section, Spot, back, place, put, sections, step};
use crate::screens::binder::tree::outline;

fn id(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

fn node(n: u8, kind: &str, words: u32, children: Vec<TreeNode>) -> TreeNode {
    TreeNode {
        page: PageSummary {
            id: id(n),
            title: format!("Page {n}"),
            kind: KindKey::new(kind).unwrap(),
            status: None,
            synopsis: String::new(),
            words,
            updated: Timestamp::from_millis(0),
        },
        children,
    }
}

fn scene(n: u8) -> TreeNode {
    node(n, "scene", 10, vec![])
}

/// Part 2 › (chapter 3 › scenes 4, 5, 6), (chapter 7, empty); part 8 › chapter 9 › scene 10.
fn book() -> Vec<Section> {
    let third = node(3, "chapter", 0, vec![scene(4), scene(5), scene(6)]);
    let first = node(2, "part", 0, vec![third, node(7, "chapter", 0, vec![])]);
    let second = node(8, "part", 0, vec![node(9, "chapter", 0, vec![scene(10)])]);
    let tree = [node(1, "book", 0, vec![first, second])];
    sections(&outline(&tree))
}

fn moved(n: u8, parent: u8, before: Option<u8>) -> MovePage {
    MovePage {
        id: id(n),
        parent: Some(id(parent)),
        before: before.map(id),
    }
}

fn shape(sections: &[Section]) -> Vec<(Option<PageId>, usize)> {
    let heading = |it: &Section| it.heading.as_ref().map(|row| row.page.id);
    sections
        .iter()
        .map(|it| (heading(it), it.cards.len()))
        .collect()
}

#[test]
fn an_empty_chapter_is_a_section_scenes_can_go_to() {
    let board = book();
    let expected = [(2, 0), (3, 3), (7, 0), (8, 0), (9, 1)];
    let expected = expected.map(|(n, cards)| (Some(id(n)), cards));
    assert_eq!(shape(&board), expected);
    let empty = Spot {
        section: 2,
        index: 0,
    };
    assert_eq!(put(&board, id(4), empty), Some(moved(4, 7, None)));
    let part = Spot {
        section: 3,
        index: 0,
    };
    assert_eq!(put(&board, id(4), part), None, "not beside chapters");
}

#[test]
fn a_book_written_into_chapters_shows_them_as_cards() {
    let written = [node(
        1,
        "book",
        0,
        vec![
            node(2, "chapter", 90, vec![]),
            node(3, "chapter", 0, vec![]),
        ],
    )];
    let board = sections(&outline(&written));
    assert_eq!(shape(&board), [(None, 2)]);
    assert_eq!(step(&board, id(2), true), Some(moved(2, 1, None)));
    let kind = board.first().and_then(Section::new_kind).unwrap();
    assert_eq!(kind.as_str(), "chapter");
}

#[test]
fn a_written_chapter_between_others_keeps_its_place() {
    let mixed = [node(
        1,
        "book",
        0,
        vec![
            node(2, "chapter", 0, vec![scene(3)]),
            node(4, "chapter", 90, vec![]),
            node(5, "chapter", 0, vec![scene(6)]),
        ],
    )];
    let board = sections(&outline(&mixed));
    assert_eq!(
        shape(&board),
        [(Some(id(2)), 1), (None, 1), (Some(id(5)), 1)]
    );
    let after = Spot {
        section: 1,
        index: 1,
    };
    assert_eq!(put(&board, id(4), after), None, "already there");
    assert_eq!(put(&board, id(3), after), None, "a scene is no chapter");
    let into = Spot {
        section: 0,
        index: 1,
    };
    assert_eq!(put(&board, id(4), into), None, "no chapter in a chapter");
}

#[test]
fn a_card_goes_before_another_or_last() {
    let board = book();
    let at = |index| Spot { section: 1, index };
    assert_eq!(put(&board, id(6), at(0)), Some(moved(6, 3, Some(4))));
    assert_eq!(put(&board, id(4), at(2)), Some(moved(4, 3, Some(6))));
    assert_eq!(put(&board, id(4), at(3)), Some(moved(4, 3, None)));
    assert_eq!(put(&board, id(4), at(0)), None, "where it is");
    assert_eq!(put(&board, id(4), at(1)), None, "where it is");
    assert_eq!(
        back(&board, id(5)),
        Some(moved(5, 3, Some(6))),
        "the way back"
    );
}

#[test]
fn steps_cross_into_the_next_chapter_and_stop_at_the_ends() {
    let board = book();
    assert_eq!(step(&board, id(4), true), Some(moved(4, 3, Some(6))));
    assert_eq!(step(&board, id(5), true), Some(moved(5, 3, None)));
    assert_eq!(step(&board, id(5), false), Some(moved(5, 3, Some(4))));
    assert_eq!(
        step(&board, id(6), true),
        Some(moved(6, 7, None)),
        "the empty one"
    );
    assert_eq!(step(&board, id(10), false), Some(moved(10, 7, None)));
    assert_eq!(step(&board, id(4), false), None, "the first scene");
    assert_eq!(step(&board, id(10), true), None, "the last scene");
    let words = place(&board, id(5));
    assert_eq!(words.as_deref(), Some("2 of 3 in Page 3"));
}
