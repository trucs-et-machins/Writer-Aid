//! Marks, setups and payoffs follow their passage to where it is now.

use core::ops::Range;

use wa_api::ApiError;
use wa_domain::{Anchor, Mark, MarkRecord, Page, PageId};

use super::journal::Work;

/// A page and its text.
#[derive(Clone, Copy)]
pub(in crate::calls) struct Text<'a> {
    pub(in crate::calls) page: PageId,
    pub(in crate::calls) body: &'a str,
}

impl<'a> Text<'a> {
    pub(in crate::calls) const fn of(page: &'a Page) -> Self {
        Self {
            page: page.id,
            body: page.body.as_str(),
        }
    }
}

/// Where a passage of the old text went.
pub(in crate::calls) struct Landed<'a> {
    pub(in crate::calls) on: Text<'a>,
    pub(in crate::calls) at: Range<usize>,
}

/// Moves every mark of `old` to where `place` says its passage is. A mark whose passage was
/// already lost goes to `lost` as it is, and stays listed as detached there. Marks that find
/// their passage without help are not written.
pub(in crate::calls) fn marks<'n>(
    work: &mut Work<'_, '_>,
    old: Text<'_>,
    lost: PageId,
    place: impl Fn(&Range<usize>) -> Landed<'n>,
) -> Result<(), ApiError> {
    let held: Vec<Mark> = work
        .cx
        .state
        .marks
        .values()
        .filter_map(|record| match record {
            MarkRecord::Live(mark) if mark.page == old.page => Some((**mark).clone()),
            MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
        })
        .collect();
    some(work, held, old, lost, place)
}

/// [`marks`] for `held` only.
pub(in crate::calls) fn some<'n>(
    work: &mut Work<'_, '_>,
    held: Vec<Mark>,
    old: Text<'_>,
    lost: PageId,
    place: impl Fn(&Range<usize>) -> Landed<'n>,
) -> Result<(), ApiError> {
    for mark in held {
        let mut moved = mark.clone();
        match mark.anchor.locate(old.body) {
            Some(range) => {
                let Landed { on, at } = place(&range);
                let at = within(on.body, &at);
                moved.page = on.page;
                if mark.anchor.locate(on.body) != Some(at.clone())
                    && let Some(anchor) = Anchor::around(on.body, at)
                {
                    moved.anchor = Anchor {
                        extra: mark.anchor.extra.clone(),
                        ..anchor
                    };
                }
            },
            None => moved.page = lost,
        }
        if moved != mark {
            work.mark(mark, moved)?;
        }
    }
    Ok(())
}

/// `at` cut to `body`; a passage of which nothing is left becomes the character next to it.
fn within(body: &str, at: &Range<usize>) -> Range<usize> {
    let (start, end) = (at.start.min(body.len()), at.end.min(body.len()));
    if start < end {
        return start..end;
    }
    let before = body.get(..start).and_then(|text| text.chars().next_back());
    let first = body.chars().next().map_or(0, char::len_utf8);
    before.map_or(0..first, |c| start - c.len_utf8()..start)
}
