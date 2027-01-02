//! `cast.by_chapter`: which characters each chapter names, worked out in one pass over the
//! manuscript.

mod columns;

use wa_api::{CastByChapter, CastMember, CastPage, TreeNode};
use wa_domain::{CONFLICT_TAG, Page, builtin};

use self::columns::Grid;
use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// The grid of characters and chapters.
pub(crate) fn by_chapter(state: &State) -> CastByChapter {
    let characters = characters(state);
    let binder: Vec<TreeNode> = tree::binder(state);
    let grid = columns::walk(state, &characters, &binder);
    reply(&characters, grid)
}

/// Live characters, conflict copies left out, by title.
fn characters(state: &State) -> Vec<&Page> {
    let mut found: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.kind.as_str() == builtin::CHARACTER)
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG))
        .collect();
    found.sort_by_cached_key(|page| title_key(page));
    found
}

/// Splits the characters into those named, by first appearance, and those never named.
fn reply(characters: &[&Page], grid: Grid) -> CastByChapter {
    let mut members = Vec::new();
    let mut unseen = Vec::new();
    for (character, named) in characters.iter().zip(grid.named) {
        let page = cast_page(character);
        match named.first {
            Some(first) => {
                let mut cells = named.cells;
                cells.sort_by_key(|cell| cell.column);
                members.push((first, CastMember { page, cells }));
            },
            None => unseen.push(page),
        }
    }
    members.sort_by_key(|(first, _)| *first);
    CastByChapter {
        books: grid.books,
        columns: grid.columns,
        members: members.into_iter().map(|(_, member)| member).collect(),
        unseen,
    }
}

fn cast_page(page: &Page) -> CastPage {
    CastPage {
        id: page.id,
        title: page.meta.title.clone(),
    }
}
