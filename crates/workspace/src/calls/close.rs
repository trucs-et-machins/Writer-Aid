//! `names.close`: words in the manuscript that are close to a wiki name but not it (ADR 0046).
//!
//! Nothing is changed or stored. The rule is `wa_domain::find_slips`.

use wa_api::{CloseHow, CloseList, CloseName, CloseNames, CloseSpot};
use wa_domain::{Close, Found, Page, Slip, find_slips, is_name_kind};

use crate::calls::mentions::{plain_names, spot_excerpt};
use crate::calls::{dictionary, replace};
use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// The words close to a name, by first place in reading order.
pub(crate) fn list(state: &State) -> CloseList {
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let scenes: Vec<&Page> = order
        .iter()
        .filter_map(|id| state.pages.get(id))
        .filter(|page| !replace::is_copy(page))
        .collect();
    let bodies: Vec<&str> = scenes.iter().map(|page| page.body.as_str()).collect();
    let (names, owners) = names(state);
    let slips = find_slips(&bodies, &names, &right(state));
    let mut answer = CloseList::default();
    let mut room = CloseNames::SPOTS;
    let mut seen = vec![None; scenes.len()];
    for slip in slips {
        answer.more |= slip.found.len() > room;
        let spots: Vec<CloseSpot> = slip
            .found
            .iter()
            .take(room)
            .filter_map(|found| spot(state, &scenes, &mut seen, *found))
            .collect();
        room = room.saturating_sub(spots.len());
        let Some(page) = owners.get(slip.name) else {
            continue;
        };
        if !spots.is_empty() {
            answer.list.push(close_name(state, page, slip, spots));
        }
    }
    answer
}

/// The titles and aliases of the pages that are names, and the page of each.
fn names(state: &State) -> (Vec<String>, Vec<&Page>) {
    let mut pages: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none() && !replace::is_copy(page))
        .filter(|page| is_name_kind(&page.meta.kind))
        .collect();
    pages.sort_by_cached_key(|page| title_key(page));
    pages
        .into_iter()
        .flat_map(|page| plain_names(page).into_iter().map(move |name| (name, page)))
        .unzip()
}

/// Words that are right: the writer's dictionary, with either apostrophe.
fn right(state: &State) -> Vec<String> {
    dictionary::get(state)
        .into_iter()
        .flat_map(|word| [word.replace('\'', "’"), word.replace('’', "'"), word])
        .collect()
}

/// One place; `seen` keeps each scene's version so it is worked out once.
fn spot(
    state: &State,
    scenes: &[&Page],
    seen: &mut [Option<String>],
    found: Found,
) -> Option<CloseSpot> {
    let scene = scenes.get(found.body)?;
    let version = seen.get_mut(found.body)?;
    Some(CloseSpot {
        scene: scene.id,
        title: scene.meta.title.clone(),
        seen: version.get_or_insert_with(|| replace::seen(scene)).clone(),
        at: u32::try_from(found.start).unwrap_or(u32::MAX),
        excerpt: spot_excerpt(state, &scene.body, found.start, found.end),
    })
}

fn close_name(state: &State, page: &Page, slip: Slip, spots: Vec<CloseSpot>) -> CloseName {
    CloseName {
        found: slip.word,
        name: slip.right,
        page: state.summary(page),
        how: match slip.close {
            Close::Same => CloseHow::Same,
            Close::Sound => CloseHow::Sound,
            Close::Letter => CloseHow::Letter,
        },
        rare: slip.rare,
        spots,
    }
}
