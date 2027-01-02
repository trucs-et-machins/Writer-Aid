//! The columns of the grid, filled while walking the binder tree in reading order.

use wa_api::{CastCell, CastColumn, CastPage, CastSpot, TreeNode};
use wa_domain::{Page, PageId, builtin};

use super::cast_page;
use crate::calls::ledger::Places;
use crate::calls::mentions::{Scanned, Target, spots};
use crate::state::State;

/// What the walk has found.
#[derive(Default)]
pub(super) struct Grid {
    /// The books with columns.
    pub(super) books: Vec<CastPage>,
    /// The columns, in reading order.
    pub(super) columns: Vec<CastColumn>,
    /// Where each character is named, in the order the characters were given.
    pub(super) named: Vec<Named>,
    pages_read: usize,
}

/// Where one character is named.
#[derive(Default)]
pub(super) struct Named {
    /// The place in reading order of the first page naming them.
    pub(super) first: Option<usize>,
    /// The columns naming them.
    pub(super) cells: Vec<CastCell>,
}

/// What the walk needs and never changes.
struct Source<'a> {
    state: &'a State,
    targets: Vec<Target>,
    places: Places,
}

/// The nearest book and chapter column above a page.
#[derive(Clone, Copy, Default)]
struct Above<'a> {
    book: Option<&'a Page>,
    column: Option<usize>,
}

/// A character named by a page: index, mentions, first offset.
type Found = (usize, usize, usize);

/// Reads every page of `binder` once for all of `characters`.
pub(super) fn walk(state: &State, characters: &[&Page], binder: &[TreeNode]) -> Grid {
    let source = Source {
        state,
        targets: characters.iter().map(|page| Target::of(page)).collect(),
        places: Places::of(state),
    };
    let mut grid = Grid {
        named: characters.iter().map(|_| Named::default()).collect(),
        ..Grid::default()
    };
    for node in binder {
        visit(&source, &mut grid, node, Above::default());
    }
    grid
}

/// Files one page under its column, then the pages under it.
fn visit<'a>(source: &Source<'a>, grid: &mut Grid, node: &TreeNode, above: Above<'a>) {
    let Some(page) = source.state.pages.get(&node.page.id) else {
        return;
    };
    let kind = page.meta.kind.as_str();
    let is_chapter = kind == builtin::CHAPTER;
    let is_divider = kind == builtin::BOOK || kind == builtin::PART;
    let book = if kind == builtin::BOOK {
        Some(page)
    } else {
        above.book
    };
    let found = found(source, page);
    let column = match above.column {
        Some(column) if !is_chapter => Some(column),
        _ if is_divider && found.is_empty() => None,
        _ => Some(open(source, grid, page, book)),
    };
    if let Some(column) = column {
        let counts = !is_divider && source.state.derived.words(page.id) > 0;
        file(grid, column, page, counts, &found);
    }
    grid.pages_read += 1;
    let below = Above {
        book,
        column: if is_chapter { column } else { above.column },
    };
    for child in &node.children {
        visit(source, grid, child, below);
    }
}

/// The characters `page` names, itself left out.
fn found(source: &Source<'_>, page: &Page) -> Vec<Found> {
    let text = Scanned::of(&page.body);
    source
        .targets
        .iter()
        .enumerate()
        .filter(|(_, target)| target.id != page.id)
        .filter_map(|(index, target)| {
            let spots = spots(&text, target);
            spots.first().map(|first| (index, spots.len(), first.0))
        })
        .collect()
}

/// Starts the column of `page` and answers its index.
fn open(source: &Source<'_>, grid: &mut Grid, page: &Page, book: Option<&Page>) -> usize {
    let book = book.map(|book| book_index(grid, book));
    grid.columns.push(CastColumn {
        page: cast_page(page),
        number: source.places.chapter_number(page.id),
        book,
        counts: false,
        scenes: Vec::new(),
    });
    grid.columns.len() - 1
}

fn book_index(grid: &mut Grid, book: &Page) -> u32 {
    let has = |id: PageId| grid.books.iter().position(|it| it.id == id);
    let at = has(book.id).unwrap_or_else(|| {
        grid.books.push(cast_page(book));
        grid.books.len() - 1
    });
    number(at)
}

/// Adds `page` and the characters it names to `column`.
fn file(grid: &mut Grid, column: usize, page: &Page, counts: bool, found: &[Found]) {
    let Some(into) = grid.columns.get_mut(column) else {
        return;
    };
    into.counts |= counts;
    if page.body.trim().is_empty() {
        return;
    }
    let scene = number(into.scenes.len());
    into.scenes.push(cast_page(page));
    let column = number(column);
    for &(index, mentions, at) in found {
        let Some(named) = grid.named.get_mut(index) else {
            continue;
        };
        named.first.get_or_insert(grid.pages_read);
        let spot = CastSpot {
            scene,
            mentions: number(mentions),
            at: number(at),
        };
        match named.cells.iter_mut().find(|cell| cell.column == column) {
            Some(cell) => cell.spots.push(spot),
            None => named.cells.push(CastCell {
                column,
                spots: vec![spot],
            }),
        }
    }
}

fn number(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
