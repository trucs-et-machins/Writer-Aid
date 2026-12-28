//! `scene.merge`: the next page's text goes to the end of this one, with everything that
//! points at it; the next page goes to the trash.

use wa_api::{ApiError, MergeScenes, SceneRefusal, ScenesMerged};
use wa_domain::{Behavior, Extra, Page, PageId, Pin, Relation, Snapshot, Timestamp};

use super::carry::{self, Landed, Text};
use super::journal::{self, Work};
use super::relink::{Redirect, Relinked};
use super::{details, is_copy, offset, refused, scene};
use crate::calls::history;
use crate::ctx::Ctx;
use crate::state::{State, fresh};
use crate::tree;

/// Between the two texts.
const GAP: &str = "\n\n";

/// Two texts as one.
struct Joined {
    body: String,
    /// The second text before it was joined, links changed.
    second: Relinked,
    /// Where the first text ends in `body`.
    first: usize,
    /// Where the second text starts in `body`, and how much blank space was cut before it.
    at: usize,
    skipped: usize,
}

/// Merges `call.next` into `call.id`.
pub(crate) fn merge(cx: &mut Ctx<'_>, call: &MergeScenes) -> Result<ScenesMerged, ApiError> {
    let kept = scene(cx.state, call.id)?.clone();
    let gone = scene(cx.state, call.next)?.clone();
    check(cx.state, &kept, &gone)?;
    let redirect = Redirect::new(cx.state, &gone, &kept);
    let first = redirect.body(&kept.body);
    let joined = join(&first.body, redirect.body(&gone.body));
    let (meta, differing) = details::join(&kept, &gone, &redirect);
    snapshots(cx, &kept, &gone)?;
    let ((), undo) = journal::run(cx, |work| {
        let longer = Page {
            meta,
            body: joined.body.clone(),
            ..kept.clone()
        };
        work.page(longer, true)?;
        let on = Text {
            page: kept.id,
            body: &joined.body,
        };
        carry::marks(work, Text::of(&kept), kept.id, |at| Landed {
            on,
            at: {
                let at = first.range(at);
                at.start.min(joined.first)..at.end.min(joined.first)
            },
        })?;
        carry::marks(work, Text::of(&gone), kept.id, |at| {
            let at = joined.second.range(at);
            let moved = |place: usize| place.saturating_sub(joined.skipped) + joined.at;
            let end = moved(at.end).min(joined.body.len());
            Landed {
                on,
                at: moved(at.start)..end,
            }
        })?;
        point_here(work, gone.id, kept.id)?;
        links(work, &redirect)?;
        let mut trashed = work.cx.state.page(gone.id)?.clone();
        trashed.meta.trashed = Some(work.cx.now);
        work.page(trashed, true)
    })?;
    Ok(ScenesMerged {
        at: offset(joined.at),
        differing,
        undo,
    })
}

/// Refuses a conflict copy, another kind, and a page that is not the next one.
fn check(state: &State, kept: &Page, gone: &Page) -> Result<(), ApiError> {
    let mut after = tree::siblings(state, kept.meta.parent, None)
        .into_iter()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Manuscript)
        .skip_while(|page| page.id != kept.id);
    let next = after.nth(1).map(|page| page.id);
    if next != Some(gone.id) {
        return Err(refused(SceneRefusal::NotNext));
    }
    if is_copy(kept) || is_copy(gone) {
        return Err(refused(SceneRefusal::ConflictCopy));
    }
    if kept.meta.kind != gone.meta.kind {
        return Err(refused(SceneRefusal::DifferentKind));
    }
    Ok(())
}

/// The two texts with a blank line between, blank space at the join left out. A comment
/// left open at the end of the first is closed, or it would hide the second.
fn join(first: &str, second: Relinked) -> Joined {
    let mut body = first.trim_end().to_owned();
    let end = body.len();
    let added = second.body.trim_start();
    let skipped = second.body.len() - added.len();
    if !added.is_empty() && !body.is_empty() {
        if body.matches("%%").count() % 2 == 1 {
            body.push_str("%%");
        }
        body.push_str(GAP);
    }
    let at = body.len();
    body.push_str(added);
    Joined {
        body,
        second,
        first: end,
        at,
        skipped,
    }
}

/// Keeps the page as it was, and the other one too, both in the history of the page that
/// stays, where the writer looks first. The page's own version counts as the newer one.
fn snapshots(cx: &mut Ctx<'_>, kept: &Page, gone: &Page) -> Result<(), ApiError> {
    let title = match gone.meta.title.trim() {
        "" => "Untitled",
        title => title,
    };
    let added = Snapshot {
        id: fresh()?,
        page: kept.id,
        label: format!("“{title}”, before it was merged in"),
        taken: Timestamp::from_millis(cx.now.millis().saturating_sub(1)),
        meta: gone.meta.clone(),
        body: gone.body.clone(),
        extra: Extra::new(),
    };
    cx.put_snapshot(added)?;
    history::take(cx, kept.id, format!("Before merging “{title}”"))?;
    Ok(())
}

/// Pins and relationships of page `gone` name page `kept`. A relationship between the two,
/// or one `kept` already has, stays with `gone`.
fn point_here(work: &mut Work<'_, '_>, gone: PageId, kept: PageId) -> Result<(), ApiError> {
    let pins: Vec<Pin> = work
        .cx
        .state
        .pins
        .all()
        .filter(|pin| pin.page == gone)
        .cloned()
        .collect();
    for pin in pins {
        work.pin(pin, kept)?;
    }
    let held = &work.cx.state.relations;
    let end = |page: PageId| if page == gone { kept } else { page };
    let relations: Vec<Relation> = held
        .values()
        .filter(|it| it.touches(gone) && !it.touches(kept))
        .filter(|it| {
            let moved = Relation {
                from: end(it.from),
                to: end(it.to),
                ..(*it).clone()
            };
            !held.values().any(|other| other.says_same(&moved))
        })
        .cloned()
        .collect();
    for relation in relations {
        work.relation(relation, gone, kept)?;
    }
    Ok(())
}

/// Changes the links on every other page, and keeps the marks around them in place.
fn links(work: &mut Work<'_, '_>, redirect: &Redirect) -> Result<(), ApiError> {
    for id in redirect.sources(work.cx.state) {
        let old = work.cx.state.page(id)?.clone();
        let changed = redirect.body(&old.body);
        let mut page = old.clone();
        page.body.clone_from(&changed.body);
        for value in page.meta.fields.values_mut() {
            *value = redirect.field(value);
        }
        redirect.changes(&mut page.meta.field_changes);
        if page == old {
            continue;
        }
        work.page(page, false)?;
        carry::marks(work, Text::of(&old), id, |at| Landed {
            on: Text {
                page: id,
                body: &changed.body,
            },
            at: changed.range(at),
        })?;
    }
    Ok(())
}
