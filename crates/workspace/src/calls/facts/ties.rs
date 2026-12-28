//! Dated relationships: which hold on the days of a scene. Both of their days are included.

use wa_api::RelationThen;
use wa_domain::{PageId, Relation};

use super::Seen;
use crate::state::State;

/// Relationships with a day, not conflict copies, between two different live pages.
pub(super) fn dated(state: &State) -> impl Iterator<Item = &Relation> {
    let live = |id: &PageId| {
        let page = state.pages.get(id);
        page.is_some_and(|page| page.meta.trashed.is_none())
    };
    state
        .relations
        .values()
        .filter(|it| !it.conflict && (it.start.is_some() || it.end.is_some()))
        .filter(move |it| it.from != it.to && live(&it.from) && live(&it.to))
}

/// The dated relationships that hold on one of the days `first..=last`.
pub(super) fn holding(state: &State, (first, last): (i64, i64)) -> Vec<&Relation> {
    dated(state)
        .filter(|it| it.start.is_none_or(|start| start <= last))
        .filter(|it| it.end.is_none_or(|end| end >= first))
        .collect()
}

/// Those of `holding` that `page` is an end of, by the other page's title.
pub(super) fn of(
    state: &State,
    page: PageId,
    holding: &[&Relation],
    seen: Seen<'_>,
) -> Vec<RelationThen> {
    let (first, last) = seen.days;
    let named = |day: Option<i64>| {
        let day = day.filter(|day| (first..=last).contains(day))?;
        Some(seen.calendar.day_name(day))
    };
    let mut found: Vec<RelationThen> = holding
        .iter()
        .filter_map(|relation| {
            let (other, role) = relation.seen_from(page)?;
            Some(RelationThen {
                id: relation.id,
                other,
                title: state.pages.get(&other)?.meta.title.clone(),
                role: role.to_owned(),
                began: named(relation.start),
                ends: named(relation.end),
            })
        })
        .collect();
    found.sort_by_cached_key(|it| (it.title.to_lowercase(), it.id));
    found
}
