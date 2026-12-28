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
    /// The page took it.
    stored: bool,
}

/// What a save noticed: the news for the writer, and the cuts it kept.
#[derive(Default)]
pub(crate) struct Noticed {
    pub(crate) news: Option<CutNews>,
    cuts: Vec<CutId>,
    /// Cuts part of which this save puts back: written once the page holds that part.
    shorter: Vec<Cut>,
}

/// Before `body` replaces `base` on `page`: keeps every long passage that goes with it and
/// stands nowhere else. A jar that cannot be written never stops the save.
pub(crate) fn before_save(cx: &mut Ctx<'_>, page: PageId, base: &str, body: &str) -> Noticed {
    let mut noticed = Noticed::default();
    if cx.state.jar.off || base == body {
        return noticed;
    }
    let last = cx.state.jar.last.take().filter(|it| it.page == page);
    let run = begun(last, base, body);
    let gone = passages_gone(&run.start, body);
    for range in &gone.passages {
        let Some(found) = passage(cx, page, &run.start, range) else {
            continue;
        };
        if !stands(cx.state, page, body, &found.text) {
            keep(cx, found, &run, gone.only_removed, &mut noticed);
        }
    }
    if gone.only_removed || !noticed.cuts.is_empty() {
        cx.state.jar.last = Some(Attempt {
            page,
            base: base.to_owned(),
            body: body.to_owned(),
            start: run.start,
            only_removed: gone.only_removed,
            cuts: noticed.cuts.clone(),
            stored: false,
        });
    }
    noticed
}

/// What a save goes on from.
struct Run {
    /// The text to compare with.
    start: String,
    /// The cuts already kept from it.
    cuts: Vec<CutId>,
    /// The same change sent again, because its first save failed.
    again: bool,
}

/// What the save of `body` over `base` goes on from: the text before a run of deletions at
/// one spot (Backspace), the same `base` again after a failed save, or else just `base`.
fn begun(last: Option<Attempt>, base: &str, body: &str) -> Run {
    if let Some(last) = last {
        let again = last.base == base;
        let goes_on = || {
            last.only_removed && last.body == base && passages_gone(&last.start, body).only_removed
        };
        if again || goes_on() {
            return Run {
                start: last.start,
                cuts: last.cuts,
                again: again && !last.stored,
            };
        }
    }
    Run {
        start: base.to_owned(),
        cuts: Vec::new(),
        again: false,
    }
}

/// The passage `range` of `start` as a new cut of `page`, made now.
fn passage(cx: &Ctx<'_>, page: PageId, start: &str, range: &Range<usize>) -> Option<Cut> {
    let (before, after) = Cut::context(start, range)?;
    let from = cx.state.pages.get(&page);
    let from = from.or_else(|| cx.state.gone.get(&page));
    Some(Cut {
        id: fresh().ok()?,
        page,
        title: from.map_or_else(String::new, |it| it.meta.title.clone()),
        text: start.get(range.clone())?.to_owned(),
        before,
        after,
        at: cx.now,
        day: cx.state.jar.days.today(),
        extra: Extra::new(),
    })
}

/// The cut in the jar that `new` takes the place of: one of the same run, grown or shrunk
/// since, or one that reads the same.
fn held<'a>(state: &'a State, run: &Run, new: &Cut) -> Option<&'a Cut> {
    let cuts = &state.jar.cuts;
    let of_run = || run.cuts.iter().filter_map(|id| cuts.get(id));
    let same = |cut: &&Cut| cut.page == new.page && cut.text == new.text;
    of_run()
        .find(|cut| new.text.contains(&cut.text))
        .or_else(|| of_run().find(|cut| cut.text.contains(&new.text)))
        .or_else(|| cuts.values().find(same))
}

/// Puts `new` in the jar, in the place of the cut it goes on from, if any.
fn keep(cx: &mut Ctx<'_>, new: Cut, run: &Run, only_removed: bool, noticed: &mut Noticed) {
    let Some(old) = held(cx.state, run, &new) else {
        noticed.cuts.push(new.id);
        let kept = cx.put_cut(new).is_ok();
        if !kept {
            noticed.news = Some(CutNews::Failed);
        } else if noticed.news.is_none() {
            noticed.news = Some(CutNews::Kept);
        }
        return;
    };
    let shrinks = old.text.len() > new.text.len();
    let unchanged = run.again && old.text == new.text;
    let next = Cut {
        id: old.id,
        extra: old.extra.clone(),
        ..new
    };
    noticed.cuts.push(next.id);
    if shrinks && only_removed {
        noticed.shorter.push(next);
    } else if !shrinks && !unchanged && cx.put_cut(next).is_err() {
        noticed.news = Some(CutNews::Failed);
    }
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
/// that one was gone): the cuts `noticed` belong to `to`, those put back in part get shorter,
/// and each cut whose whole text a live page now holds leaves the jar. A file that cannot be
/// written or deleted waits.
pub(crate) fn after_save(
    cx: &mut Ctx<'_>,
    (from, to): (PageId, PageId),
    (base, body): (&str, &str),
    noticed: Noticed,
) {
    if let Some(last) = &mut cx.state.jar.last {
        last.stored = true;
    }
    if cx.state.jar.cuts.is_empty() {
        return;
    }
    for cut in noticed.shorter {
        let _later = cx.put_cut(cut);
    }
    if from != to {
        for id in &noticed.cuts {
            if let Some(cut) = cx.state.jar.cuts.get(id).cloned() {
                let _later = cx.put_cut(Cut { page: to, ..cut });
            }
        }
    }
    if !cx.state.pages.get(&to).is_some_and(is_live) {
        return;
    }
    let much_came = !passages_gone(body, base).passages.is_empty();
    let cuts = cx.state.jar.cuts.values();
    let back = cuts.filter(|cut| cut.page == to || cut.page == from || much_came);
    let back = back.filter(|cut| body.contains(&cut.text));
    let ids: Vec<CutId> = back.map(|cut| cut.id).collect();
    for id in ids {
        let _later = cx.drop_cut(id);
    }
}
