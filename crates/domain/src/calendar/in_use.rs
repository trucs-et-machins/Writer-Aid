//! Which calendar page a vault reads its story dates in (ADR 0017): the only place that says so.

use super::StoryCalendar;
use crate::kind::builtin;
use crate::page::Page;

/// Tag of a page kept as another version (a conflict copy, an import, a restore).
pub const CONFLICT_TAG: &str = "conflict";

/// Whether `page` is kept as another version.
pub fn is_version(page: &Page) -> bool {
    page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// Whether `page` is a live page holding a calendar.
pub fn is_calendar(page: &Page) -> bool {
    page.meta.trashed.is_none()
        && page.meta.calendar.is_some()
        && page.meta.kind.as_str() == builtin::CALENDAR
}

/// Live calendar pages: the one in use (the oldest that is not another version, then the
/// lowest id), and the others. A page arriving later never takes over.
pub fn calendar_pages<'a>(
    pages: impl IntoIterator<Item = &'a Page>,
) -> (Option<&'a Page>, Vec<&'a Page>) {
    let mut found: Vec<&Page> = pages.into_iter().filter(|page| is_calendar(page)).collect();
    found.sort_by_key(|page| (is_version(page), page.meta.created, page.id));
    match found.first() {
        Some(first) if !is_version(first) => {
            let used = found.remove(0);
            (Some(used), found)
        },
        _ => (None, found),
    }
}

/// The calendar dates are shown in: the one in use, or plain days.
pub fn calendar_in_use<'a>(pages: impl IntoIterator<Item = &'a Page>) -> StoryCalendar {
    calendar_pages(pages)
        .0
        .and_then(|page| page.meta.calendar.clone())
        .unwrap_or_default()
}
