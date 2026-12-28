//! Marks follow their passage onto the new words, and back.

use core::ops::Range;

use wa_domain::{Mark, MarkId, MarkRecord, Page, PageId, moved_to};

use crate::calls::scenes::carry::{self, Landed, Text};
use crate::calls::scenes::journal::Work;
use crate::state::State;

/// The marks on a page.
pub(super) fn on(state: &State, page: PageId) -> Vec<Mark> {
    let live = state.marks.values().filter_map(|record| match record {
        MarkRecord::Live(mark) if mark.page == page => Some((**mark).clone()),
        MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
    });
    live.collect()
}

/// Moves each of `held` from the text of `old` to `new`, which `edits` lead to. One that
/// fails does not stop the others; answers whether any could not follow.
pub(super) fn follow(
    work: &mut Work<'_, '_>,
    held: Vec<Mark>,
    (old, new): (&Page, &str),
    edits: &[(Range<usize>, usize)],
) -> bool {
    let on = Text {
        page: old.id,
        body: new,
    };
    let mut behind = false;
    for mark in held {
        let Some(was) = mark.anchor.locate(&old.body) else {
            continue;
        };
        let id = mark.id;
        let moved = carry::some(work, vec![mark], Text::of(old), old.id, |at| Landed {
            on,
            at: moved_to(edits, at),
        });
        let wanted = moved_to(edits, &was);
        behind |=
            moved.is_err() || (!wanted.is_empty() && now(work.cx.state, id, new) != Some(wanted));
    }
    behind
}

/// Where a mark is in `body` now.
fn now(state: &State, id: MarkId, body: &str) -> Option<Range<usize>> {
    match state.marks.get(&id)? {
        MarkRecord::Live(mark) => mark.anchor.locate(body),
        MarkRecord::Gone(_) => None,
    }
}
