//! What is true in a scene, as lines (ADR 0038): each fact with the changes on the scene's
//! days beside it, and the dated relationships. Used beside a scene and by a sheet seen from one.

use leptos::prelude::{
    ClassAttribute, CollectView, CustomAttribute, ElementChild, IntoView, component, view,
};
use wa_api::{FactThen, RelationThen};

use super::super::text::shown_title;
use super::changes::NOTHING;

/// The lines of one fact: what held when the scene's days began, then each change on them.
pub fn fact_lines(fact: &FactThen) -> Vec<String> {
    let words = |value: &Option<String>| value.clone().unwrap_or_else(|| NOTHING.to_owned());
    let changes = fact
        .during
        .iter()
        .map(|change| format!("{} from {}", words(&change.value), change.when));
    core::iter::once(words(&fact.before))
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
        let lines = fact_lines(&fact).into_iter().enumerate();
        let values = lines
            .map(|(at, line)| {
                view! { <dd class="wa-then__value" data-change=(at > 0).then_some("")>{line}</dd> }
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

    use super::{fact_lines, relation_line};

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
        assert_eq!(fact_lines(&fact), ["blue", "grey from 14 Thaw · evening"]);
        fact.before = None;
        fact.during[0].value = None;
        assert_eq!(
            fact_lines(&fact),
            ["nothing known", "nothing known from 14 Thaw · evening"]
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
