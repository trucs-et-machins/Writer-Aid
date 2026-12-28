//! Notices the long passages a text save takes out, before the page is written, and takes
//! those that stand in a page again out of the jar, after it is (ADR 0037).

use core::ops::Range;

use wa_api::CutNews;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Cut, CutId, Extra, Page, PageId, passages_gone};

use crate::ctx::Ctx;
use crate::state::{State, fresh};

/// A text save that took something out, kept until the next one.
pub(crate) struct Attempt {
    page: PageId,
    base: String,
    body: String,
    /// The text a run of deletions at one spot began with; else `base`.
    start: String,
    only_removed: bool,
    cuts: Vec<CutId>,
}

/// What a save noticed: the news for the writer, and the cuts it kept.
#[derive(Default)]
pub(crate) struct Noticed {
    pub(crate) news: Option<CutNews>,
    cuts: Vec<CutId>,
}

/// Before `body` replaces `base` on `page`: keeps every long passage that goes with it and
/// stands nowhere else. A jar that cannot be written never stops the save.
pub(crate) fn before_save(cx: &mut Ctx<'_>, page: PageId, base: &str, body: &str) -> Noticed {
    let mut noticed = Noticed::default();
    if cx.state.jar.off || base == body {
        return noticed;
    }
    let last = cx.state.jar.last.take().filter(|it| it.page == page);
    let (start, before) = begun(last, base, body);
    let gone = passages_gone(&start, body);
    for range in gone.passages {
        let Some(text) = start.get(range.clone()) else {
            continue;
        };
        if stands(cx.state, page, body, text) {
            continue;
        }
        let held = held(cx.state, page, &before, text);
        let is_new = held.is_none();
        match keep(cx, page, held, (&start, &range)) {
            Some(id) => {
                noticed.cuts.push(id);
                if is_new && noticed.news.is_none() {
                    noticed.news = Some(CutNews::Kept);
                }
            },
            None => noticed.news = Some(CutNews::Failed),
        }
    }
    if gone.only_removed || !noticed.cuts.is_empty() {
        cx.state.jar.last = Some(Attempt {
            page,
            base: base.to_owned(),
            body: body.to_owned(),
            start,
            only_removed: gone.only_removed,
            cuts: noticed.cuts.clone(),
        });
    }
    noticed
}

/// The text to compare with, and the cuts already kept from it: the text before a run of
/// deletions at one spot (Backspace), or the same `base` again after a failed save.
fn begun(last: Option<Attempt>, base: &str, body: &str) -> (String, Vec<CutId>) {
    let Some(last) = last else {
        return (base.to_owned(), Vec::new());
    };
    let again = last.base == base;
    let goes_on =
        || last.only_removed && last.body == base && passages_gone(&last.start, body).only_removed;
    if again || goes_on() {
        (last.start, last.cuts)
    } else {
        (base.to_owned(), Vec::new())
    }
}

/// The cut in the jar that `text` replaces: a shorter one of the same run, or the same one.
fn held(state: &State, page: PageId, run: &[CutId], text: &str) -> Option<CutId> {
    let cuts = &state.jar.cuts;
    let grown = |id: &&CutId| cuts.get(id).is_some_and(|cut| text.contains(&cut.text));
    run.iter().find(grown).copied().or_else(|| {
        let same = |cut: &&Cut| cut.page == page && cut.text == text;
        cuts.values().find(same).map(|cut| cut.id)
    })
}

/// Writes the passage `range` of `start` to the jar, over the cut `held`; `None` if it could
/// not be written.
fn keep(
    cx: &mut Ctx<'_>,
    page: PageId,
    held: Option<CutId>,
    (start, range): (&str, &Range<usize>),
) -> Option<CutId> {
    let text = start.get(range.clone())?.to_owned();
    let (before, after) = Cut::context(start, range)?;
    let old = held.and_then(|id| cx.state.jar.cuts.get(&id));
    if let Some(old) = old.filter(|old| old.text == text) {
        return Some(old.id);
    }
    let from = cx.state.pages.get(&page);
    let from = from.or_else(|| cx.state.gone.get(&page));
    let cut = Cut {
        id: old.map(|cut| cut.id).or_else(|| fresh().ok())?,
        page,
        title: from.map_or_else(String::new, |it| it.meta.title.clone()),
        text,
        before,
        after,
        at: cx.now,
        day: cx.state.jar.days.today(),
        extra: old.map_or_else(Extra::new, |cut| cut.extra.clone()),
    };
    let id = cut.id;
    cx.put_cut(cut).ok().map(|()| id)
}

/// Whether a page other than a conflict copy or one in the trash.
fn is_live(page: &Page) -> bool {
    page.meta.trashed.is_none() && !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// Whether `text` stands whole in `body`, the new text of `page`, or in another live page.
fn stands(state: &State, page: PageId, body: &str, text: &str) -> bool {
    let elsewhere = |it: &&Page| it.id != page && is_live(it);
    body.contains(text)
        || state
            .pages
            .values()
            .filter(elsewhere)
            .any(|it| it.body.contains(text))
}

/// After `body` was stored as page `to`, saved over `base` as page `from` (the same, unless
/// that one was gone): the cuts `noticed` belong to `to`, and each cut whose whole text the
/// page now holds leaves the jar. A file that cannot be written or deleted waits.
pub(crate) fn after_save(
    cx: &mut Ctx<'_>,
    (from, to): (PageId, PageId),
    (base, body): (&str, &str),
    noticed: &Noticed,
) {
    if cx.state.jar.cuts.is_empty() {
        return;
    }
    if from != to {
        for id in &noticed.cuts {
            if let Some(cut) = cx.state.jar.cuts.get(id).cloned() {
                let _later = cx.put_cut(Cut { page: to, ..cut });
            }
        }
    }
    let live = cx.state.pages.get(&to).is_some_and(is_live);
    let much_came = live && !passages_gone(body, base).passages.is_empty();
    let cuts = cx.state.jar.cuts.values();
    let back = cuts.filter(|cut| cut.page == to || cut.page == from || much_came);
    let back = back.filter(|cut| body.contains(&cut.text));
    let ids: Vec<CutId> = back.map(|cut| cut.id).collect();
    for id in ids {
        let _later = cx.drop_cut(id);
    }
}
