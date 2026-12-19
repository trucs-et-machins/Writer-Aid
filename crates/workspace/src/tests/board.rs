//! `timeline.board`: groups, lanes by first appearance, lives, dated relationships,
//! findings, and 500 dated scenes with 40 characters.

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wa_domain::{
    Extra, KindKey, Page, PageId, Relation, RelationId, StoryDate, StoryMoment, Timestamp,
};

use super::{me, ok};
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

fn id(n: usize, tag: u8) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..8].copy_from_slice(&n.to_be_bytes());
    bytes[15] = tag;
    PageId::from_bytes(bytes)
}

fn page(id: PageId, kind: &str, title: &str, parent: Option<PageId>, body: String) -> Page {
    let mut meta = blank_meta(
        KindKey::new(kind).unwrap(),
        title.to_owned(),
        Timestamp::from_millis(0),
    );
    meta.parent = parent;
    Page {
        id,
        meta,
        body,
        extra: Extra::new(),
    }
}

fn dated(mut page: Page, day: i64, end: Option<i64>) -> Page {
    let mut date = StoryDate::on(day);
    date.end = end.map(StoryMoment::on);
    page.meta.story_date = Some(date);
    page
}

fn open(pages: Vec<Page>, relations: Vec<Relation>) -> Workspace<MemoryStore> {
    let loaded = Loaded {
        pages,
        relations,
        ..Loaded::default()
    };
    Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default())
}

fn relation(from: PageId, to: PageId, start: Option<i64>, end: Option<i64>) -> Relation {
    let mut bytes = [9; 16];
    bytes[0] = from.as_bytes()[7] + 16 * to.as_bytes()[7];
    Relation {
        id: RelationId::from_bytes(bytes),
        from,
        to,
        label: "friend of".to_owned(),
        back: "friend of".to_owned(),
        note: String::new(),
        start,
        end,
        conflict: false,
        created: Timestamp::from_millis(0),
        updated: Timestamp::from_millis(0),
        extra: Extra::new(),
    }
}

/// A book › part › chapter with two dated scenes and one undated; Ada dies on day 15;
/// Cy is in no scene; one dated and one undated relationship.
fn small() -> Workspace<MemoryStore> {
    let (book, part, chapter) = (id(0, 1), id(1, 1), id(2, 1));
    let (ada, bo, cy) = (id(0, 2), id(1, 2), id(2, 2));
    let scene = |n, title: &str, body: String| page(id(n, 3), "scene", title, Some(chapter), body);
    let pages = vec![
        page(book, "book", "Book", None, String::new()),
        page(part, "part", "Part One", Some(book), String::new()),
        page(chapter, "chapter", "Chapter 1", Some(part), String::new()),
        dated(scene(0, "Dawn", "Bo waits.".to_owned()), 10, None),
        dated(scene(1, "Dusk", format!("[[@{ada}]] and Bo.")), 20, None),
        scene(2, "Someday", "Ada again.".to_owned()),
        dated(
            page(ada, "character", "Ada", Some(book), String::new()),
            0,
            Some(15),
        ),
        page(bo, "character", "Bo", Some(book), String::new()),
        page(cy, "character", "Cy", Some(book), String::new()),
    ];
    let relations = vec![
        relation(ada, bo, Some(12), None),
        relation(bo, cy, None, None),
    ];
    open(pages, relations)
}

#[test]
fn the_board_groups_scenes_and_builds_lanes_from_appearances() {
    let ada = id(0, 2);
    let mut ws = small();
    let board = ok(&mut ws, "timeline.board", Value::Null);
    let groups: Vec<&str> = titles(&board["groups"], "title");
    assert_eq!(groups, ["Chapter 1", "Part One"], "chapter met first");
    assert_eq!(board["scenes"][0]["chapter"], 0);
    assert_eq!(board["scenes"][0]["part"], 1);
    let lanes: Vec<&str> = board["characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["page"]["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        lanes,
        ["Bo", "Ada"],
        "by first appearance; Cy is in no dated scene"
    );
    assert_eq!(
        board["scenes"][1]["characters"],
        json!([1, 0]),
        "in text order"
    );
    assert_eq!(board["characters"][1]["life"]["end"]["day"], 15, "death");
    assert_eq!(board["characters"][1]["died"], "Day 16");
    assert_eq!(board["undated"][0]["title"], "Someday");
    assert_eq!(
        board["relations"].as_array().unwrap().len(),
        1,
        "dated only"
    );
    assert_eq!(board["relations"][0]["start"], 12);
    assert_eq!(board["findings"][0]["kind"], "after_death");
    assert_eq!(board["findings"][0]["character"], json!(ada));
}

fn titles<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    let all = list.as_array().unwrap();
    all.iter().map(|item| item[key].as_str().unwrap()).collect()
}

const SCENES: usize = 500;
const CHARACTERS: usize = 40;

#[test]
fn a_board_of_500_scenes_and_40_characters_is_quick() {
    let book = id(0, 1);
    let mut pages = vec![page(book, "book", "Book", None, String::new())];
    for n in 0..CHARACTERS {
        let who = page(
            id(n, 2),
            "character",
            &format!("Person{n}"),
            Some(book),
            String::new(),
        );
        pages.push(dated(who, -1000, None));
    }
    for n in 0..SCENES {
        let mut body = String::from("Rain on the glass. ");
        for step in [0, 3, 11] {
            write!(body, "Person{} spoke. ", (n + step) % CHARACTERS).unwrap();
        }
        write!(body, "[[@{}]] listened.", id((n * 7) % CHARACTERS, 2)).unwrap();
        let scene = page(id(n, 3), "scene", &format!("Scene {n}"), Some(book), body);
        let day = i64::try_from(n).unwrap() * 2;
        pages.push(dated(scene, day, (n % 9 == 0).then_some(day + 3)));
    }
    let mut ws = open(pages, Vec::new());
    let started = Instant::now();
    let board = ok(&mut ws, "timeline.board", Value::Null);
    let took = started.elapsed();
    println!("timeline.board with {SCENES} scenes and {CHARACTERS} characters: {took:?}");
    assert_eq!(board["scenes"].as_array().unwrap().len(), SCENES);
    assert_eq!(board["characters"].as_array().unwrap().len(), CHARACTERS);
    assert!(took < Duration::from_secs(5), "timeline.board in {took:?}");
}
