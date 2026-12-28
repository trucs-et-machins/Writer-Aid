//! `trash.read`: everything written on a trashed page or one of its snapshots. Read-only.

use wa_api::{ApiError, TrashReading, TrashText, TrashedBelow};
use wa_domain::{FieldValue, PageId, PageMeta, SnapshotId, is_hidden_kind};

use super::heap::Heap;
use crate::backlinks;
use crate::calls::history;
use crate::state::State;
use crate::text::replace_links;

/// The trashed page `id`, or its snapshot; `NotFound` when it is not in the trash.
pub(crate) fn read(
    state: &State,
    id: PageId,
    snapshot: Option<SnapshotId>,
) -> Result<TrashReading, ApiError> {
    let page = state.page(id)?;
    if is_hidden_kind(&page.meta.kind) {
        return Err(ApiError::NotFound);
    }
    let heap = Heap::new(state);
    let entry = heap
        .entry(id, heap.outermost().contains(&id))
        .ok_or(ApiError::NotFound)?;
    let shown = match snapshot {
        None => text(state, &page.meta, &page.body),
        Some(wanted) => {
            let found = state.snapshots.get(&wanted).filter(|it| it.page == id);
            let found = found.ok_or(ApiError::NotFound)?;
            text(state, &found.meta, &found.body)
        },
    };
    let together = heap.together(page);
    let below = heap
        .purged(id)
        .into_iter()
        .skip(1)
        .filter_map(|below| {
            let found = state.pages.get(&below)?;
            Some(TrashedBelow {
                id: below,
                title: found.meta.title.clone(),
                kind: found.meta.kind.clone(),
                words: state.derived.words(below),
                together: together.contains(&below),
            })
        })
        .collect();
    Ok(TrashReading {
        entry,
        text: shown,
        snapshots: history::list(state, id)?,
        below,
    })
}

/// What was written in `meta` and `body`.
fn text(state: &State, meta: &PageMeta, body: &str) -> TrashText {
    TrashText {
        title: meta.title.clone(),
        synopsis: meta.synopsis.clone(),
        aliases: meta.aliases.clone(),
        tags: meta.tags.clone(),
        fields: fields(state, meta),
        body: replace_links(body, |link| match backlinks::visible(state, link) {
            shown if shown.is_empty() => "(missing page)".to_owned(),
            shown => shown,
        }),
    }
}

/// The filled fields: those of the kind's sheet in its order, then any other by key.
fn fields(state: &State, meta: &PageMeta) -> Vec<(String, String)> {
    let sheet = state.spec(&meta.kind).map_or(&[][..], |spec| &spec.fields);
    let known = sheet
        .iter()
        .filter_map(|field| Some((field.label.clone(), meta.fields.get(&field.key)?)));
    let other = meta
        .fields
        .iter()
        .filter(|(key, _)| !sheet.iter().any(|field| field.key == **key))
        .map(|(key, value)| (key.as_str().to_owned(), value));
    known
        .chain(other)
        .map(|(label, value)| (label, shown(state, value)))
        .filter(|(_, value)| !value.trim().is_empty())
        .collect()
}

/// A field's value as words.
fn shown(state: &State, value: &FieldValue) -> String {
    let title = |id: &PageId| match state.pages.get(id) {
        Some(page) => page.meta.title.clone(),
        None => "(missing page)".to_owned(),
    };
    match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => text.clone(),
        FieldValue::Number(number) => number.to_string(),
        FieldValue::Link(id) => title(id),
        FieldValue::Links(ids) => ids.iter().map(title).collect::<Vec<_>>().join(", "),
    }
}
