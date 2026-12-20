use wa_api::{
    BoardCharacter, BoardFinding, BoardRelation, BoardScene, FindingKind, PageSummary, StoryBoard,
};
use wa_domain::{KindKey, PageId, StoryDate, StoryMoment, Timestamp};

use super::{Model, ROWS, extent};
use crate::screens::timeline::visual::marks::MarkKind;

/// A page id made of one byte.
pub fn id(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

/// A page summary.
///
/// # Panics
/// Never: the kind is a valid key.
pub fn summary(n: u8, title: &str) -> PageSummary {
    PageSummary {
        id: id(n),
        title: title.to_owned(),
        kind: KindKey::new("scene").unwrap(),
        status: None,
        synopsis: String::new(),
        words: 0,
        updated: Timestamp::from_millis(0),
    }
}

/// A date on `day`, at `time`.
pub fn at(day: i64, time: &str) -> StoryDate {
    let mut date = StoryDate::on(day);
    date.start.time = time.to_owned();
    date
}

/// A dated scene naming `characters`.
pub fn scene(n: u8, date: StoryDate, characters: Vec<u32>) -> BoardScene {
    BoardScene {
        page: summary(n, &format!("Scene {n}")),
        when: format!("Day {}", date.start.day + 1),
        date,
        chapter: Some(0),
        part: None,
        characters,
    }
}

/// A character with an optional life.
pub fn person(n: u8, title: &str, life: Option<StoryDate>) -> BoardCharacter {
    BoardCharacter {
        page: summary(n, title),
        born: life
            .as_ref()
            .map_or_else(String::new, |_| "the start".to_owned()),
        died: life
            .as_ref()
            .and_then(|l| l.end.as_ref())
            .map_or_else(String::new, |_| "the end".to_owned()),
        life,
    }
}

/// Three scenes: day 10 (untimed), day 10 at dawn, days 12 to 14; Ada dies on day 11.
pub fn board() -> StoryBoard {
    let mut ranged = StoryDate::on(12);
    ranged.end = Some(StoryMoment::on(14));
    let mut life = StoryDate::on(-30);
    life.end = Some(StoryMoment::on(11));
    StoryBoard {
        scenes: vec![
            scene(1, at(10, ""), vec![0]),
            scene(2, at(10, "dawn"), vec![1, 0]),
            scene(3, ranged, vec![0]),
        ],
        characters: vec![person(20, "Ada", Some(life)), person(21, "Bo", None)],
        relations: vec![BoardRelation {
            from: id(20),
            to: id(21),
            from_title: "Ada".to_owned(),
            to_title: "Bo".to_owned(),
            label: "mentor of".to_owned(),
            back: "student of".to_owned(),
            start: Some(10),
            end: None,
        }],
        findings: vec![BoardFinding {
            kind: FindingKind::AfterDeath,
            scene: id(3),
            character: id(20),
            other_when: "Day 12".to_owned(),
        }],
        ..StoryBoard::default()
    }
}

#[test]
fn dates_become_days_on_the_axis() {
    assert_eq!(extent(&at(10, "")), (10.0, 11.0), "a whole day");
    let (start, end) = extent(&at(10, "noon"));
    assert!(
        (start - 10.5).abs() < 1e-9 && (end - start - 1.0 / 24.0).abs() < 1e-9,
        "an hour"
    );
    let mut range = at(3, "");
    range.end = Some(StoryMoment::on(5));
    assert_eq!(extent(&range), (3.0, 6.0), "to the end of its last day");
}

#[test]
fn overlapping_scenes_stack_in_rows() {
    let model = Model::new(board());
    let rows: Vec<usize> = model.blocks.iter().map(|b| b.row).collect();
    assert_eq!(
        rows,
        [0, 1, 0],
        "dawn overlaps the whole day; day 12 is free again"
    );
    let mut many = board();
    many.scenes = (0..5).map(|n| scene(n, at(1, ""), vec![])).collect();
    let crowded = Model::new(many);
    assert!(
        crowded.blocks.iter().all(|b| b.row < ROWS),
        "never more rows than drawn"
    );
    assert_eq!(Model::new(board()).extent(), Some((10.0, 15.0)));
}

#[test]
fn lanes_hold_each_characters_scenes() {
    let model = Model::new(board());
    assert_eq!(model.people[0].title, "Ada");
    assert_eq!(model.people[0].blocks, [0, 1, 2], "Ada is everywhere");
    assert_eq!(model.people[1].blocks, [1], "Bo once");
    assert_eq!(model.people[0].life, "Born the start · died the end");
    assert_eq!(model.block_of(id(3)), Some(2));
    assert_eq!(
        model.longest_gap(0),
        Some((1.0, 0)),
        "away on day 11, after the first scene"
    );
    assert_eq!(model.longest_gap(1), None, "one scene, no gap");
}

#[test]
fn markers_say_what_they_mark() {
    let model = Model::new(board());
    let ada: Vec<(MarkKind, &str)> = model.people[0]
        .markers
        .iter()
        .map(|&n| (model.markers[n].kind, model.markers[n].title.as_str()))
        .collect();
    assert_eq!(
        ada,
        [
            (MarkKind::Born, "Born"),
            (MarkKind::Began, "Mentor of Bo"),
            (MarkKind::Died, "Died"),
            (MarkKind::Finding, "Named after their death"),
        ],
        "by day"
    );
    let bo = &model.markers[model.people[1].markers[0]];
    assert_eq!(
        (bo.kind, bo.title.as_str()),
        (MarkKind::Began, "Student of Ada")
    );
    assert_eq!(
        bo.detail, "From Day 11",
        "day 10 reads Day 11 without months"
    );
    let red = model
        .markers
        .iter()
        .find(|m| m.kind == MarkKind::Finding)
        .unwrap();
    assert!((red.at - 12.0).abs() < 1e-9, "at the scene");
    assert_eq!(red.detail, "In “Scene 3”, Day 13 · died Day 12");
}
