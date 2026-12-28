//! The rows as drawn: the words of each shown cell, in the chosen sort.

use core::cmp::Ordering;

use wa_api::{Column, TableRow, TableSort, TitleEntry};
use wa_domain::{FieldKey, FieldValue, PageId, Timestamp};

use crate::clock::ago;
use crate::screens::page::sheet::changes::changes_in_story;
use crate::screens::page::text::shown_title;
use crate::screens::wiki::text::{fact, shown};

/// What a cell sorts by. Empty cells go last whichever way the column is sorted.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SortKey {
    /// A number, a count or a time.
    Number(i64),
    /// Words, lowercased.
    Text(String),
    /// Nothing there.
    Empty,
}

/// One row ready to draw.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Line {
    /// The page.
    pub id: PageId,
    /// Its title, "Untitled" when blank.
    pub title: String,
    /// The words of each shown column, in order.
    pub cells: Vec<String>,
    /// The shown fields that change in the story: their cells open the history.
    pub changing: Vec<FieldKey>,
    /// In the trash.
    pub trashed: bool,
}

/// What the table needs to know to put words in cells.
#[derive(Debug)]
pub struct Context<'a> {
    /// Every page's title, for link fields.
    pub titles: &'a [TitleEntry],
    /// The time now, for "Edited".
    pub now: Timestamp,
}

/// The words and the sort key of one cell.
pub fn cell(row: &TableRow, column: &Column, cx: &Context<'_>) -> (String, SortKey) {
    match column {
        Column::Title => {
            let title = shown_title(&row.meta.title);
            let key = SortKey::Text(title.to_lowercase());
            (title, key)
        },
        Column::Field(key) => {
            let (fields, changes) = (&row.meta.fields, &row.meta.field_changes);
            let words = fact(key, fields, changes, cx.titles).unwrap_or_default();
            let start = fields.get(key);
            let by = start.map_or(SortKey::Empty, |value| field_key(value, cx.titles));
            (words, by)
        },
        Column::Tags => {
            let tags = row.meta.tags.join(", ");
            let key = text_key(&tags);
            (tags, key)
        },
        Column::Scenes => {
            let words = if row.scenes == 0 {
                "—".to_owned()
            } else {
                row.scenes.to_string()
            };
            (words, SortKey::Number(i64::from(row.scenes)))
        },
        Column::Edited => (
            ago(cx.now, row.updated),
            SortKey::Number(row.updated.millis()),
        ),
    }
}

/// What a value sorts by; a field that changes sorts by its value before any change.
fn field_key(value: &FieldValue, titles: &[TitleEntry]) -> SortKey {
    match value {
        FieldValue::Number(number) => SortKey::Number(*number),
        FieldValue::Text(_)
        | FieldValue::Choice(_)
        | FieldValue::Link(_)
        | FieldValue::Links(_) => text_key(&shown(value, titles).unwrap_or_default()),
    }
}

/// The shown fields of `row` that change in the story.
fn changing(row: &TableRow, shown: &[Column]) -> Vec<FieldKey> {
    let fields = shown.iter().filter_map(|column| match column {
        Column::Field(key) => Some(key),
        Column::Title | Column::Tags | Column::Scenes | Column::Edited => None,
    });
    fields
        .filter(|key| changes_in_story(&row.meta, key))
        .cloned()
        .collect()
}

fn text_key(words: &str) -> SortKey {
    if words.trim().is_empty() {
        SortKey::Empty
    } else {
        SortKey::Text(words.trim().to_lowercase())
    }
}

/// Orders two keys; empty ones last either way.
pub fn compare(a: &SortKey, b: &SortKey, descending: bool) -> Ordering {
    match (a, b) {
        (SortKey::Empty, SortKey::Empty) => Ordering::Equal,
        (SortKey::Empty, _) => Ordering::Greater,
        (_, SortKey::Empty) => Ordering::Less,
        _ if descending => b.cmp(a),
        _ => a.cmp(b),
    }
}

/// `rows` as lines with the `shown` columns, sorted by `sort` (by title when `None`), ties by title.
pub fn lines(
    rows: &[&TableRow],
    shown: &[Column],
    sort: Option<&TableSort>,
    cx: &Context<'_>,
) -> Vec<Line> {
    let by = sort.map_or(&Column::Title, |sort| &sort.column);
    let descending = sort.is_some_and(|sort| sort.descending);
    let mut keyed: Vec<(SortKey, SortKey, Line)> = rows
        .iter()
        .map(|row| {
            let (title, title_key) = cell(row, &Column::Title, cx);
            let key = cell(row, by, cx).1;
            let cells = shown.iter().map(|column| cell(row, column, cx).0).collect();
            let line = Line {
                id: row.id,
                title,
                cells,
                changing: changing(row, shown),
                trashed: row.trashed,
            };
            (key, title_key, line)
        })
        .collect();
    keyed.sort_by(|a, b| compare(&a.0, &b.0, descending).then_with(|| a.1.cmp(&b.1)));
    keyed.into_iter().map(|(_, _, line)| line).collect()
}

#[cfg(test)]
mod tests;
