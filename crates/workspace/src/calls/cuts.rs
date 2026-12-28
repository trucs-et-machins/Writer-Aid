//! `cut.list`, `cut.place`, `cut.to_note`, `cut.delete` and `cut.empty` (ADR 0037).

use wa_api::{ApiError, CreatePage, CutEntry, CutList, CutPage, CutSpot, PlaceCut};
use wa_domain::{Cut, CutId, PageId, builtin, cut_words};

use super::{pages, peek};
use crate::ctx::Ctx;
use crate::state::{State, invalid, kind_key};
use crate::text::capture_title;

/// Every cut in the jar, newest first.
pub(crate) fn list(state: &State) -> CutList {
    let mut cuts: Vec<&Cut> = state.jar.cuts.values().collect();
    cuts.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    CutList {
        cuts: cuts.into_iter().map(|cut| entry(state, cut)).collect(),
        unreadable: state.jar.unreadable,
    }
}

fn entry(state: &State, cut: &Cut) -> CutEntry {
    let page = state.pages.get(&cut.page);
    let parent = page.and_then(|page| state.pages.get(&page.meta.parent?));
    CutEntry {
        id: cut.id,
        page: cut.page,
        now: match page {
            None => CutPage::Gone,
            Some(page) if page.meta.trashed.is_some() => CutPage::Trashed,
            Some(_) => CutPage::Here,
        },
        title: page.map_or_else(|| cut.title.clone(), |page| page.meta.title.clone()),
        under: parent.map(|parent| parent.meta.title.clone()),
        at: cut.at,
        words: cut_words(&cut.text),
        days_left: cut.days_left(state.jar.days.today()),
        excerpt: peek::excerpt(state, &cut.text),
        text: cut.text.clone(),
    }
}

fn find(state: &State, id: CutId) -> Result<&Cut, ApiError> {
    state.jar.cuts.get(&id).ok_or(ApiError::NotFound)
}

/// Where a cut goes in the text on screen: its old place, or the end when that is gone.
pub(crate) fn place(state: &State, call: &PlaceCut) -> Result<CutSpot, ApiError> {
    let cut = find(state, call.id)?;
    let (at, insert, sure) = match cut.place(&call.body) {
        Some(at) => (at, cut.fitted(&call.body, at), true),
        None => (call.body.len(), cut.at_end(&call.body), false),
    };
    let at = u32::try_from(at).map_err(|_err| invalid("this page is too long"))?;
    Ok(CutSpot { at, insert, sure })
}

/// Keeps a cut for good as a note. It leaves the jar only once the note is stored.
pub(crate) fn to_note(cx: &mut Ctx<'_>, id: CutId) -> Result<PageId, ApiError> {
    let text = find(cx.state, id)?.text.clone();
    let call = CreatePage {
        kind: kind_key(builtin::NOTE)?,
        title: capture_title(&text).unwrap_or_default(),
        parent: None,
        after: None,
    };
    let mut page = pages::new_page(cx.state, &call, cx.now)?;
    page.body = text;
    let note = page.id;
    cx.put_page(page)?;
    let _later = cx.drop_cut(id);
    cx.state.jar.last = None;
    Ok(note)
}

/// Deletes one cut now.
pub(crate) fn delete(cx: &mut Ctx<'_>, id: CutId) -> Result<(), ApiError> {
    find(cx.state, id)?;
    cx.drop_cut(id)?;
    cx.state.jar.last = None;
    Ok(())
}

/// Deletes everything the jar holds on this device.
pub(crate) fn empty(cx: &mut Ctx<'_>) -> Result<(), ApiError> {
    cx.state.jar.last = None;
    cx.store.clear_cuts()?;
    cx.state.jar.cuts.clear();
    cx.state.jar.unreadable = 0;
    Ok(())
}
