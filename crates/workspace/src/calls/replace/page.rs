//! The searched parts of a page, and the page with the ticked places changed.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::{ReplaceWhat, SkipReason, SpotAt, SpotPlace};
use wa_domain::{
    Behavior, Edit, EditedText, FieldValue, Finder, Hit, Page, PageId, fit, is_hidden_kind,
    replace_hits,
};

use crate::backlinks::names;
use crate::state::State;

/// The parts of `page` a replacement may change. Titles outside the manuscript are names:
/// renaming the page is the way.
pub(super) fn parts<'a>(state: &State, page: &'a Page) -> Vec<(SpotPlace, &'a str)> {
    let mut parts = Vec::new();
    if state.behavior(&page.meta.kind) == Behavior::Manuscript {
        parts.push((SpotPlace::Title, page.meta.title.as_str()));
    }
    parts.push((SpotPlace::Synopsis, page.meta.synopsis.as_str()));
    let (start, later) = (&page.meta.fields, &page.meta.field_changes);
    let keys: BTreeSet<_> = start.keys().chain(later.keys()).collect();
    for key in keys {
        if let Some(FieldValue::Text(text)) = start.get(key) {
            parts.push((SpotPlace::Field(key.clone()), text.as_str()));
        }
        for (at, change) in later.get(key).into_iter().flatten().enumerate() {
            if let Some(FieldValue::Text(text)) = &change.value {
                parts.push((SpotPlace::Change(key.clone(), offset(at)), text.as_str()));
            }
        }
    }
    parts.push((SpotPlace::Text, page.body.as_str()));
    parts
}

/// The words that go where `hit` is in `text`.
pub(super) fn becomes(what: &ReplaceWhat, text: &str, hit: &Hit) -> String {
    let found = text.get(hit.at.clone()).unwrap_or_default();
    fit(found, &what.find, what.with.trim_matches(' '))
}

/// An offset for a reply.
pub(super) fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The page each title or other name leads to, when only one answers to it.
pub(super) struct Names(BTreeMap<String, Option<PageId>>);

impl Names {
    pub(super) fn of(state: &State) -> Self {
        let mut found = BTreeMap::new();
        let live = state
            .pages
            .values()
            .filter(|it| it.meta.trashed.is_none() && !is_hidden_kind(&it.meta.kind));
        for page in live {
            for name in names(page) {
                let only = found.entry(name).or_insert(Some(page.id));
                if *only != Some(page.id) {
                    *only = None;
                }
            }
        }
        Self(found)
    }

    fn page(&self, title: &str) -> Option<PageId> {
        *self.0.get(&crate::text::fold(title))?
    }
}

/// `page` with the `ticked` places changed, and how its text did.
pub(super) fn changed(
    state: &State,
    page: &Page,
    (what, finder): (&ReplaceWhat, &Finder),
    ticked: &[SpotAt],
    names: &Names,
) -> Result<(Page, EditedText), SkipReason> {
    let mut left: BTreeSet<&SpotAt> = ticked.iter().collect();
    let mut after = page.clone();
    let mut body = EditedText {
        text: page.body.clone(),
        edits: Vec::new(),
    };
    for (place, text) in parts(state, page) {
        let edits: Vec<Edit> = finder
            .hits(text)
            .into_iter()
            .filter(|hit| {
                left.remove(&SpotAt {
                    place: place.clone(),
                    offset: offset(hit.at.start),
                })
            })
            .map(|hit| Edit {
                text: becomes(what, text, &hit),
                at: hit.at,
            })
            .collect();
        if edits.is_empty() {
            continue;
        }
        let page_of = |title: &str| names.page(title);
        let new = replace_hits(text, &edits, page_of).ok_or(SkipReason::Markup)?;
        match place {
            SpotPlace::Title => after.meta.title = new.text,
            SpotPlace::Synopsis => after.meta.synopsis = new.text,
            SpotPlace::Field(key) => {
                after.meta.fields.insert(key, FieldValue::Text(new.text));
            },
            SpotPlace::Change(key, at) => {
                let changes = after.meta.field_changes.get_mut(&key).into_iter().flatten();
                let change = changes.zip(0_u32..).find(|(_, n)| *n == at);
                let (change, _) = change.ok_or(SkipReason::Changed)?;
                change.value = Some(FieldValue::Text(new.text));
            },
            SpotPlace::Text => body = new,
        }
    }
    if !left.is_empty() {
        return Err(SkipReason::Changed);
    }
    after.body.clone_from(&body.text);
    Ok((after, body))
}
