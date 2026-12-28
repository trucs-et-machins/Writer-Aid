//! Filter chips over a kind's rows: tags, "has field X", mentioned or not, not in the trash.
//! Chips of different families combine with AND, and so do several tags or fields.

use std::collections::BTreeSet;

use wa_api::{Column, TableRow};
use wa_domain::{FieldDef, FieldKey, FieldValue};

use super::prefs::label;
use crate::screens::page::sheet::changes::act::Fact;
use crate::screens::wiki::text::matches;

/// One chip.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Chip {
    /// Has this tag.
    Tag(String),
    /// Has a value in this field.
    Has(FieldKey),
    /// Named in the manuscript (`true`) or never (`false`).
    Mentioned(bool),
    /// Not in the trash.
    NotTrashed,
}

/// The chips that are on. The default leaves only the trash out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filters {
    /// Tags every row must have.
    pub tags: BTreeSet<String>,
    /// Fields every row must have filled.
    pub has: BTreeSet<FieldKey>,
    /// Named in the manuscript or not; `None` either way.
    pub mentioned: Option<bool>,
    /// Trashed pages are shown too.
    pub with_trash: bool,
}

impl Filters {
    /// Whether `row` passes every chip that is on.
    pub fn keeps(&self, row: &TableRow) -> bool {
        (self.with_trash || !row.trashed)
            && self.mentioned.is_none_or(|named| (row.scenes > 0) == named)
            && self.tags.iter().all(|tag| row.meta.tags.contains(tag))
            && self.has.iter().all(|key| filled(row, key))
    }

    /// Whether `chip` is on.
    pub fn is_on(&self, chip: &Chip) -> bool {
        match chip {
            Chip::Tag(tag) => self.tags.contains(tag),
            Chip::Has(key) => self.has.contains(key),
            Chip::Mentioned(named) => self.mentioned == Some(*named),
            Chip::NotTrashed => !self.with_trash,
        }
    }

    /// Turns `chip` on or off; the two "mentioned" chips exclude each other.
    pub fn toggle(&mut self, chip: &Chip) {
        let on = self.is_on(chip);
        match chip {
            Chip::Tag(tag) if on => _ = self.tags.remove(tag),
            Chip::Tag(tag) => _ = self.tags.insert(tag.clone()),
            Chip::Has(key) if on => _ = self.has.remove(key),
            Chip::Has(key) => _ = self.has.insert(key.clone()),
            Chip::Mentioned(named) => self.mentioned = (!on).then_some(*named),
            Chip::NotTrashed => self.with_trash = on,
        }
    }

    /// The same filters with `chip` on.
    fn with(&self, chip: &Chip) -> Self {
        let mut on = self.clone();
        if !on.is_on(chip) {
            on.toggle(chip);
        }
        on
    }
}

/// Whether `row` has a value under `key`, at some time in the story.
fn filled(row: &TableRow, key: &FieldKey) -> bool {
    Fact::of(&row.meta, key).values().any(|value| match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => !text.trim().is_empty(),
        FieldValue::Links(ids) => !ids.is_empty(),
        FieldValue::Number(_) | FieldValue::Link(_) => true,
    })
}

/// The rows whose title or an alias holds `needle`.
pub fn found<'a>(rows: &'a [TableRow], needle: &str) -> Vec<&'a TableRow> {
    rows.iter()
        .filter(|row| matches(&row.meta.title, &row.meta.aliases, needle))
        .collect()
}

/// The rows `filters` keep.
pub fn kept<'a>(rows: &[&'a TableRow], filters: &Filters) -> Vec<&'a TableRow> {
    rows.iter()
        .copied()
        .filter(|row| filters.keeps(row))
        .collect()
}

/// How many rows would show with `chip` on as well.
pub fn count(rows: &[&TableRow], filters: &Filters, chip: &Chip) -> usize {
    let on = filters.with(chip);
    rows.iter().filter(|row| on.keeps(row)).count()
}

/// The chips worth offering: tags in use, fields someone filled, both "mentioned" chips,
/// and "not in trash" when the trash holds some.
pub fn offered(rows: &[TableRow], fields: &[FieldDef]) -> Vec<Chip> {
    let mut tags: Vec<&String> = rows.iter().flat_map(|row| &row.meta.tags).collect();
    tags.sort_by_cached_key(|tag| (tag.to_lowercase(), (*tag).clone()));
    tags.dedup();
    let has = fields
        .iter()
        .filter(|def| rows.iter().any(|row| filled(row, &def.key)))
        .map(|def| Chip::Has(def.key.clone()));
    let trash = rows
        .iter()
        .any(|row| row.trashed)
        .then_some(Chip::NotTrashed);
    tags.into_iter()
        .map(|tag| Chip::Tag(tag.clone()))
        .chain(has)
        .chain([Chip::Mentioned(true), Chip::Mentioned(false)])
        .chain(trash)
        .collect()
}

/// The words on a chip.
pub fn chip_label(chip: &Chip, fields: &[FieldDef]) -> String {
    match chip {
        Chip::Tag(tag) => format!("#{tag}"),
        Chip::Has(key) => format!("Has {}", label(&Column::Field(key.clone()), fields)),
        Chip::Mentioned(true) => "In the manuscript".to_owned(),
        Chip::Mentioned(false) => "Never mentioned".to_owned(),
        Chip::NotTrashed => "Not in trash".to_owned(),
    }
}

#[cfg(test)]
mod tests;
