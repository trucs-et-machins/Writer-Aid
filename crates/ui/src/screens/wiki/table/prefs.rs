//! The columns of a kind's table on this device: which show, in what order, and the sort.
//! Pure; the screen keeps the result in `Settings.tables` (keys only).

use wa_api::{Column, TableSort, TableView};
use wa_domain::FieldDef;

/// Every column after the title, in the usual order: the sheet fields, then tags, scenes
/// and last change.
pub fn usual(fields: &[FieldDef]) -> Vec<Column> {
    fields
        .iter()
        .map(|def| Column::Field(def.key.clone()))
        .chain([Column::Tags, Column::Scenes, Column::Edited])
        .collect()
}

/// Every column after the title in the writer's order: the ones they placed (still in the
/// template), then the others in the usual order.
pub fn ordered(view: &TableView, fields: &[FieldDef]) -> Vec<Column> {
    let all = usual(fields);
    let mut out: Vec<Column> = Vec::with_capacity(all.len());
    for column in view.order.iter().chain(&all) {
        if all.contains(column) && !out.contains(column) {
            out.push(column.clone());
        }
    }
    out
}

/// The columns on screen after the title, in order.
pub fn shown(view: &TableView, fields: &[FieldDef]) -> Vec<Column> {
    ordered(view, fields)
        .into_iter()
        .filter(|column| !view.hidden.contains(column))
        .collect()
}

/// Hides a shown column, or shows a hidden one.
pub fn toggle(view: &mut TableView, column: &Column) {
    if let Some(at) = view.hidden.iter().position(|it| it == column) {
        view.hidden.remove(at);
    } else {
        view.hidden.push(column.clone());
    }
}

/// Moves a column one place earlier (`earlier`) or later; the whole order is kept from then on.
pub fn shift(view: &mut TableView, fields: &[FieldDef], column: &Column, earlier: bool) {
    let mut order = ordered(view, fields);
    let Some(at) = order.iter().position(|it| it == column) else {
        return;
    };
    let to = if earlier {
        at.checked_sub(1)
    } else {
        Some(at + 1)
    };
    if let Some(to) = to.filter(|to| *to < order.len()) {
        order.swap(at, to);
        view.order = order;
    }
}

/// Sorts by `column`: A to Z (or smallest, oldest) first; again on the same column turns it round.
pub fn sort_by(view: &mut TableView, column: Column) {
    let descending = view
        .sort
        .as_ref()
        .is_some_and(|sort| sort.column == column && !sort.descending);
    view.sort = Some(TableSort { column, descending });
}

/// The heading of a column.
pub fn label(column: &Column, fields: &[FieldDef]) -> String {
    match column {
        Column::Title => "Title".to_owned(),
        Column::Field(key) => fields
            .iter()
            .find(|def| def.key == *key)
            .map_or_else(|| key.to_string(), |def| def.label.clone()),
        Column::Tags => "Tags".to_owned(),
        Column::Scenes => "Scenes".to_owned(),
        Column::Edited => "Edited".to_owned(),
    }
}

#[cfg(test)]
mod tests;
