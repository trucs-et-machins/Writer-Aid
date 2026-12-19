//! `timeline.board`: what the visual timeline draws, worked out in memory from the pages,
//! their dates, the relationships and the continuity lint. Nothing is stored.

mod cast;

use std::collections::BTreeMap;

use wa_api::{BoardFinding, BoardGroup, BoardRelation, BoardScene, StoryBoard, TimelineEntry};
use wa_domain::{Page, PageId, builtin};

use self::cast::{Cast, characters};
use super::{calendar, timeline};
use crate::calls::continuity;
use crate::state::State;
use crate::tree;

/// The board: dated scenes with their groups and characters, then lanes, relationships and
/// findings for the characters named in them.
pub(crate) fn board(state: &State) -> StoryBoard {
    let calendar = calendar(state);
    let line = timeline(state);
    let cast = Cast::new(state);
    let mut groups = Groups::default();
    let mut lanes = Lanes::default();
    let scenes: Vec<BoardScene> = line
        .dated
        .into_iter()
        .map(|entry| scene(state, entry, &cast, &mut groups, &mut lanes))
        .collect();
    let on_board: Vec<PageId> = lanes.order.iter().filter_map(|&n| cast.id(n)).collect();
    StoryBoard {
        characters: characters(state, &cast, &lanes.order, &calendar),
        relations: relations(state, &on_board),
        findings: findings(state, &on_board),
        calendar,
        groups: groups.list,
        scenes,
        undated: line.undated,
    }
}

/// Chapters and parts met so far, each once.
#[derive(Default)]
struct Groups {
    list: Vec<BoardGroup>,
    seen: BTreeMap<PageId, u32>,
}

impl Groups {
    fn index(&mut self, page: &Page) -> u32 {
        let next = u32::try_from(self.list.len()).unwrap_or(u32::MAX);
        *self.seen.entry(page.id).or_insert_with(|| {
            self.list.push(BoardGroup {
                id: page.id,
                title: page.meta.title.clone(),
            });
            next
        })
    }
}

/// Characters met so far (indexes into the cast), and their lane numbers.
#[derive(Default)]
struct Lanes {
    order: Vec<usize>,
    lane: BTreeMap<usize, u32>,
}

impl Lanes {
    fn index(&mut self, who: usize) -> u32 {
        let next = u32::try_from(self.order.len()).unwrap_or(u32::MAX);
        *self.lane.entry(who).or_insert_with(|| {
            self.order.push(who);
            next
        })
    }
}

/// One timeline entry with its nearest chapter and part, and the characters it names.
fn scene(
    state: &State,
    entry: TimelineEntry,
    cast: &Cast<'_>,
    groups: &mut Groups,
    lanes: &mut Lanes,
) -> BoardScene {
    let above = tree::ancestors(state, entry.page.id);
    let nearest = |kind: &str| {
        above
            .iter()
            .rev()
            .find(|page| page.meta.kind.as_str() == kind)
    };
    let chapter = nearest(builtin::CHAPTER).map(|page| groups.index(page));
    let part = nearest(builtin::PART).map(|page| groups.index(page));
    let named = state
        .pages
        .get(&entry.page.id)
        .map_or_else(Vec::new, |page| cast.named_in(page));
    BoardScene {
        characters: named.into_iter().map(|who| lanes.index(who)).collect(),
        page: entry.page,
        date: entry.date,
        when: entry.when,
        chapter,
        part,
    }
}

/// Live relationships with a start or an end day that touch a character on the board.
fn relations(state: &State, on_board: &[PageId]) -> Vec<BoardRelation> {
    let live = |id: &PageId| {
        state
            .pages
            .get(id)
            .is_some_and(|page| page.meta.trashed.is_none())
    };
    let title = |id: &PageId| {
        state
            .pages
            .get(id)
            .map_or_else(String::new, |page| page.meta.title.clone())
    };
    state
        .relations
        .values()
        .filter(|rel| !rel.conflict && (rel.start.is_some() || rel.end.is_some()))
        .filter(|rel| live(&rel.from) && live(&rel.to) && rel.from != rel.to)
        .filter(|rel| on_board.contains(&rel.from) || on_board.contains(&rel.to))
        .map(|rel| BoardRelation {
            from: rel.from,
            to: rel.to,
            from_title: title(&rel.from),
            to_title: title(&rel.to),
            label: rel.label.clone(),
            back: rel.back.clone(),
            start: rel.start,
            end: rel.end,
        })
        .collect()
}

/// After-death and before-birth findings about characters on the board.
fn findings(state: &State, on_board: &[PageId]) -> Vec<BoardFinding> {
    continuity::lives(state)
        .into_iter()
        .filter_map(|found| {
            let character = found.other.as_ref()?.id;
            on_board.contains(&character).then_some(BoardFinding {
                kind: found.kind,
                scene: found.page.id,
                character,
                other_when: found.other_when,
            })
        })
        .collect()
}
