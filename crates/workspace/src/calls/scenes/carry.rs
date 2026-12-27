//! Marks, setups and payoffs follow their passage to where it is now.

use core::ops::Range;

use wa_api::ApiError;
use wa_domain::{Anchor, Mark, MarkRecord, Page, PageId};

use super::journal::Work;

/// A page and its text.
#[derive(Clone, Copy)]
pub(super) struct Text<'a> {
    pub(super) page: PageId,
    pub(super) body: &'a str,
}

impl<'a> Text<'a> {
    pub(super) const fn of(page: &'a Page) -> Self {
        Self {
            page: page.id,
            body: page.body.as_str(),
        }
    }
}

/// Where a passage of the old text went.
pub(super) struct Landed<'a> {
    pub(super) on: Text<'a>,
    pub(super) at: Range<usize>,
}

/// Moves every mark of `old` to where `place` says its passage is. A mark whose passage was
/// already lost goes to `lost` as it is, and stays listed as detached there. Marks that find
/// their passage without help are not written.
pub(super) fn marks<'n>(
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
    for mark in held {
        let mut moved = mark.clone();
        match mark.anchor.locate(old.body) {
            Some(range) => {
                let Landed { on, at } = place(&range);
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
