//! What is true in a scene, as lines (ADR 0038): each fact with the changes on the scene's
//! days beside it, and the dated relationships. Used beside a scene and by a sheet seen from one.

use leptos::prelude::{ClassAttribute, CollectView, ElementChild, IntoView, component, view};
use wa_api::{FactThen, RelationThen};

use super::super::text::shown_title;
use super::changes::NOTHING;

/// The values of one fact: what held when the scene's days began, then each change on them
/// with its date.
pub fn values(fact: &FactThen) -> Vec<(String, Option<String>)> {
    let words = |value: &Option<String>| value.clone().unwrap_or_else(|| NOTHING.to_owned());
    let changes = fact
        .during
        .iter()
        .map(|change| (words(&change.value), Some(format!("from {}", change.when))));
    core::iter::once((words(&fact.before), None))
        .chain(changes)
        .collect()
}

/// What the other page is, and the date if it begins or ends on the scene's days.
pub fn relation_line(relation: &RelationThen) -> String {
    let began = relation.began.as_ref().map(|day| format!("from {day}"));
    let ends = relation.ends.as_ref().map(|day| format!("until {day}"));
    core::iter::once(relation.role.clone())
        .chain(began)
        .chain(ends)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Facts and relationships as a list of names and values.
#[component]
pub fn ThenLines(
    /// The facts, in sheet order.
    facts: Vec<FactThen>,
    /// The relationships that hold.
    relations: Vec<RelationThen>,
) -> impl IntoView {
    let facts = facts.into_iter().map(|fact| {
        let values = values(&fact)
            .into_iter()
            .map(|(value, when)| {
                let when = when.map(|when| view! { <span class="wa-then__when">{when}</span> });
                view! { <dd class="wa-then__value">{value}{when}</dd> }
            })
            .collect_view();
        view! { <div class="wa-then__row"><dt class="wa-then__label">{fact.label}</dt>{values}</div> }
    });
    let relations = relations.into_iter().map(|relation| {
        let line = relation_line(&relation);
        view! {
            <div class="wa-then__row">
                <dt class="wa-then__label">{shown_title(&relation.title)}</dt>
                <dd class="wa-then__value">{line}</dd>
            </div>
        }
    });
    view! { <dl class="wa-then">{facts.collect_view()}{relations.collect_view()}</dl> }
}

#[cfg(test)]
mod tests {
    use wa_api::{ChangeThen, FactThen, RelationThen};
    use wa_domain::{FieldKey, PageId, RelationId};

    use super::{relation_line, values};

    #[test]
    fn a_change_on_the_scenes_day_stands_beside_the_value_before_it() {
        let mut fact = FactThen {
            key: FieldKey::new("eyes").unwrap(),
            label: "Eyes".to_owned(),
            before: Some("blue".to_owned()),
            during: vec![ChangeThen {
                when: "14 Thaw · evening".to_owned(),
                value: Some("grey".to_owned()),
            }],
        };
        let read = |value: &str, when: Option<&str>| (value.to_owned(), when.map(str::to_owned));
        let evening = Some("from 14 Thaw · evening");
        assert_eq!(values(&fact), [read("blue", None), read("grey", evening)]);
        fact.before = None;
        fact.during[0].value = None;
        assert_eq!(
            values(&fact),
            [read("nothing known", None), read("nothing known", evening)]
        );
    }

    #[test]
    fn a_relationship_says_when_it_begins_or_ends_in_the_scene() {
        let mut relation = RelationThen {
            id: RelationId::from_bytes([1; 16]),
            other: PageId::from_bytes([2; 16]),
            title: "Bram".to_owned(),
            role: "partner of".to_owned(),
            began: None,
            ends: None,
        };
        assert_eq!(relation_line(&relation), "partner of");
        relation.began = Some("14 Thaw".to_owned());
        relation.ends = Some("15 Thaw".to_owned());
        assert_eq!(
            relation_line(&relation),
            "partner of · from 14 Thaw · until 15 Thaw"
        );
    }
}
