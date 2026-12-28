//! Facts dated by a scene that has moved since: a change whose scene no longer covers its
//! day (ADR 0038). The fact keeps its date, so the writer decides.

use wa_api::{Finding, FindingKind};
use wa_domain::Page;

use super::{Scan, finding, is_copy, key};
use crate::calls::facts::label;
use crate::text::title_key;

/// Every change whose scene is live and dated on other days, by the sheet's title.
pub(super) fn moved(scan: &Scan<'_>) -> Vec<Finding> {
    let pages = scan.state.pages.values();
    let mut sheets: Vec<&Page> = pages
        .filter(|page| !page.meta.field_changes.is_empty())
        .filter(|page| page.meta.trashed.is_none() && !is_copy(page))
        .collect();
    sheets.sort_by_cached_key(|page| title_key(page));
    sheets
        .into_iter()
        .flat_map(|sheet| on_sheet(scan, sheet))
        .collect()
}

fn on_sheet(scan: &Scan<'_>, sheet: &Page) -> Vec<Finding> {
    let state = scan.state;
    let mut found = Vec::new();
    for (field, changes) in &sheet.meta.field_changes {
        for (at, change) in changes.iter().enumerate() {
            let scene = change.scene.and_then(|id| state.pages.get(&id));
            let Some(scene) = scene.filter(|scene| scene.meta.trashed.is_none()) else {
                continue;
            };
            let Some(date) = &scene.meta.story_date else {
                continue;
            };
            if (date.start.day..=date.last_day()).contains(&change.from.day) {
                continue;
            }
            let key = format!("{}:{field}:{at}", key("fact", &[sheet.id]));
            let mut one = finding(state, FindingKind::FactMoved, sheet, key);
            one.other = Some(state.summary(scene));
            one.name = label(state, &sheet.meta.kind, field);
            one.when = change.from.name(&scan.calendar);
            one.other_when = date.name(&scan.calendar);
            found.push(one);
        }
    }
    found
}
