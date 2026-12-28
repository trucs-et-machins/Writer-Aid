//! A line under a question about a fact that changes in the story: the answer is what holds
//! first, and the changes stay.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, IntoView, Memo, RwSignal, With, component, view,
};
use wa_api::{EditableMeta, TitleEntry};
use wa_domain::{FieldKey, StoryCalendar, in_order};

use crate::screens::page::session::PageState;
use crate::screens::page::sheet::changes::line;
use crate::state::use_app;

/// "Later changes stay as they are: grey, from 14 Thaw 312"; `None` for a fact that never
/// changes.
pub fn later(
    meta: &EditableMeta,
    key: &FieldKey,
    calendar: &StoryCalendar,
    titles: &[TitleEntry],
) -> Option<String> {
    let changes = meta.field_changes.get(key)?;
    let lines: Vec<String> = in_order(changes)
        .into_iter()
        .map(|change| line(change, calendar, titles))
        .collect();
    (!lines.is_empty()).then(|| format!("Later changes stay as they are: {}", lines.join("; ")))
}

/// The line, if the fact changes.
#[component]
pub fn LaterChanges(
    /// The page interviewed.
    state: PageState,
    /// The field asked about.
    key: FieldKey,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
) -> impl IntoView {
    let app = use_app();
    let words = Memo::new(move |_| {
        let (meta, calendar, titles) = (state.meta, calendar, app.titles);
        meta.with(|meta| {
            calendar.with(|named| titles.with(|titles| later(meta, &key, named, titles)))
        })
    });
    move || {
        words
            .get()
            .map(|words| view! { <p class="wa-interview__later">{words}</p> })
    }
}

#[cfg(test)]
mod tests {
    use wa_api::EditableMeta;
    use wa_domain::{Extra, FieldChange, FieldKey, FieldValue, StoryCalendar, StoryMoment};

    use super::later;

    #[test]
    fn only_a_fact_that_changes_has_a_line() {
        let key = FieldKey::new("eyes").unwrap();
        let mut meta = EditableMeta::default();
        let calendar = StoryCalendar::default();
        assert_eq!(later(&meta, &key, &calendar, &[]), None);
        let change = |day, value: Option<&str>| FieldChange {
            from: StoryMoment::on(day),
            value: value.map(|text| FieldValue::Text(text.to_owned())),
            scene: None,
            extra: Extra::new(),
        };
        meta.field_changes
            .insert(key.clone(), vec![change(8, None), change(3, Some("grey"))]);
        assert_eq!(
            later(&meta, &key, &calendar, &[]).as_deref(),
            Some("Later changes stay as they are: grey, from Day 4; nothing known, from Day 9"),
            "in story order"
        );
    }
}
