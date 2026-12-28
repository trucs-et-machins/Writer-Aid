//! Markers on character lanes.
//!
//! Births and deaths (a character's date, as the continuity lint
//! reads it), the days relationships begin and end (ADR 0018), and continuity findings.
//! Each carries the words of its hover card. Pure.

use wa_api::{BoardRelation, FindingKind, StoryBoard};
use wa_domain::{PageId, StoryMoment};

use super::model::{Block, moment};
use crate::screens::page::text::shown_title;

/// What a marker marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// A birth.
    Born,
    /// A death.
    Died,
    /// A relationship begins.
    Began,
    /// A relationship ends.
    Ended,
    /// A possible continuity problem (a red dot).
    Finding,
}

/// One marker on a lane.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    /// The lane: an index into `Model::people`.
    pub person: usize,
    /// The day it sits on.
    pub at: f64,
    /// What it marks.
    pub kind: MarkKind,
    /// The card's title: "Died", "Mentor of Iris", "Named after their death".
    pub title: String,
    /// The card's line: the date, or the scene and the date it clashes with.
    pub detail: String,
    /// The scene it is about, for findings.
    pub scene: Option<PageId>,
}

/// Every marker of the board, lane by lane.
pub fn markers(board: &StoryBoard, blocks: &[Block]) -> Vec<Marker> {
    let mut found = lives(board);
    found.extend(relations(board));
    found.extend(findings(board, blocks));
    found.sort_by(|a, b| a.person.cmp(&b.person).then(a.at.total_cmp(&b.at)));
    found
}

/// The lane of a character, if they have one.
fn lane(board: &StoryBoard, id: PageId) -> Option<usize> {
    board.characters.iter().position(|c| c.page.id == id)
}

/// Births and deaths.
fn lives(board: &StoryBoard) -> Vec<Marker> {
    let mut found = Vec::new();
    for (person, who) in board.characters.iter().enumerate() {
        let Some(life) = &who.life else { continue };
        found.push(mark(person, &life.start, MarkKind::Born, "Born", &who.born));
        if let Some(end) = &life.end {
            found.push(mark(person, end, MarkKind::Died, "Died", &who.died));
        }
    }
    found
}

/// The days relationships begin and end, on both ends' lanes.
fn relations(board: &StoryBoard) -> Vec<Marker> {
    let mut found = Vec::new();
    for rel in &board.relations {
        for (me, role, other) in ends(rel) {
            let Some(person) = lane(board, me) else {
                continue;
            };
            let what = format!("{} {}", capital(role), shown_title(other));
            let days = [
                (rel.start, MarkKind::Began, "From"),
                (rel.end, MarkKind::Ended, "Until"),
            ];
            for (day, kind, word) in days {
                let Some(day) = day else { continue };
                let when = format!("{word} {}", board.calendar.day_name(day));
                found.push(mark(person, &StoryMoment::on(day), kind, &what, &when));
            }
        }
    }
    found
}

/// Characters named outside their lives, as red dots at the scene.
fn findings(board: &StoryBoard, blocks: &[Block]) -> Vec<Marker> {
    let mut found = Vec::new();
    for clash in &board.findings {
        let (Some(person), Some(block)) = (
            lane(board, clash.character),
            blocks.iter().find(|b| b.page == clash.scene),
        ) else {
            continue;
        };
        let (title, other) = match clash.kind {
            FindingKind::BeforeBirth => ("Named before their birth", "born"),
            FindingKind::AfterDeath
            | FindingKind::DanglingLink
            | FindingKind::Undated
            | FindingKind::OutOfOrder
            | FindingKind::Relationship
            | FindingKind::OpenSetup
            | FindingKind::OrphanPayoff
            | FindingKind::FactMoved => ("Named after their death", "died"),
        };
        found.push(Marker {
            person,
            at: block.start,
            kind: MarkKind::Finding,
            title: title.to_owned(),
            detail: format!(
                "In “{}”, {} · {other} {}",
                block.title, block.when, clash.other_when
            ),
            scene: Some(clash.scene),
        });
    }
    found
}

/// Both ends of a relationship: the page, what it is to the other, the other's title.
const fn ends(rel: &BoardRelation) -> [(PageId, &str, &str); 2] {
    [
        (rel.from, rel.label.as_str(), rel.to_title.as_str()),
        (rel.to, rel.back.as_str(), rel.from_title.as_str()),
    ]
}

fn mark(person: usize, at: &StoryMoment, kind: MarkKind, title: &str, detail: &str) -> Marker {
    Marker {
        person,
        at: moment(at).0,
        kind,
        title: title.to_owned(),
        detail: detail.to_owned(),
        scene: None,
    }
}

/// "mentor of" → "Mentor of".
fn capital(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    chars.next().map_or_else(
        || "Related to".to_owned(),
        |first| first.to_uppercase().chain(chars).collect(),
    )
}
