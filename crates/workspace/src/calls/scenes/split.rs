//! `scene.split`: the text after the cursor becomes a new page right below.

use wa_api::{ApiError, SceneRefusal, SceneSplit, SplitScene};
use wa_domain::{LooseEndKind, Page, PageMeta, find_links, loose_ends};

use super::carry::{self, Landed, Text};
use super::{details, is_copy, journal, refused, scene};
use crate::calls::history;
use crate::ctx::Ctx;
use crate::state::{fresh, invalid};
use crate::tree;

/// A text cut in two, blank space at the cut left out.
struct Cut<'a> {
    head: &'a str,
    tail: &'a str,
    /// Where `tail` starts in the whole text.
    from: usize,
}

/// Splits a page at `call.at`; answers the new page.
pub(crate) fn split(cx: &mut Ctx<'_>, call: &SplitScene) -> Result<SceneSplit, ApiError> {
    let page = scene(cx.state, call.id)?.clone();
    if is_copy(&page) {
        return Err(refused(SceneRefusal::ConflictCopy));
    }
    if page.body != call.base {
        return Err(refused(SceneRefusal::Changed));
    }
    let cut = cut(&page.body, call.at)?;
    history::take(cx, page.id, "Before splitting".to_owned())?;
    tree::untie(cx, page.meta.parent, None)?;
    let new = second(cx, &page, cut.tail)?;
    let made = new.id;
    let ((), undo) = journal::run(cx, |work| {
        work.page(new, true)?;
        let whole = Text::of(&page);
        carry::marks(work, whole, page.id, |at| {
            if at.start < cut.head.len() || at.end <= cut.from {
                Landed {
                    on: Text {
                        body: cut.head,
                        ..whole
                    },
                    at: at.start.min(cut.head.len())..at.end.min(cut.head.len()),
                }
            } else {
                let on = Text {
                    page: made,
                    body: cut.tail,
                };
                let at = at.start.saturating_sub(cut.from)..at.end.saturating_sub(cut.from);
                Landed { on, at }
            }
        })?;
        let mut first = work.cx.state.page(page.id)?.clone();
        cut.head.clone_into(&mut first.body);
        work.page(first, true)
    })?;
    Ok(SceneSplit { new: made, undo })
}

/// Cuts `body` at byte `at`, refusing a cut inside a comment or link, or with nothing on
/// one side.
fn cut(body: &str, at: u32) -> Result<Cut<'_>, ApiError> {
    let at = usize::try_from(at).unwrap_or(usize::MAX);
    let (head, tail) = body
        .split_at_checked(at)
        .ok_or_else(|| invalid("that is not a place in the text"))?;
    let (head, tail) = (head.trim_end(), tail.trim_start());
    if head.trim_start().is_empty() || tail.is_empty() {
        return Err(refused(SceneRefusal::NothingToSplit));
    }
    let inside = |start: usize, end: usize| start < at && at < end;
    let in_comment = loose_ends(body)
        .iter()
        .any(|it| it.kind == LooseEndKind::Comment && inside(it.start, it.end));
    if in_comment || find_links(body).iter().any(|it| inside(it.start, it.end)) {
        return Err(refused(SceneRefusal::InsideMarkup));
    }
    Ok(Cut {
        head,
        tail,
        from: body.len() - tail.len(),
    })
}

/// The new page: it goes on with the scene (status, tags, sheet, story date), while the
/// synopsis and the other names stay with the first half.
fn second(cx: &Ctx<'_>, page: &Page, text: &str) -> Result<Page, ApiError> {
    let rank = tree::rank_after(cx.state, page.meta.parent, Some(page.id), None)?;
    Ok(Page {
        id: fresh()?,
        meta: PageMeta {
            title: details::next_title(cx.state, &page.meta.title),
            rank,
            synopsis: String::new(),
            aliases: Vec::new(),
            created: cx.now,
            updated: cx.now,
            ..page.meta.clone()
        },
        body: text.to_owned(),
        extra: page.extra.clone(),
    })
}
