//! `wiki.table`: the pages of one kind as rows, with every sheet value, for the wiki's
//! table view and its filter chips.

use serde::{Deserialize, Serialize};
use wa_domain::{FieldDef, KindKey, PageId, Timestamp};

use crate::{Call, EditableMeta};

/// One page of the kind, as a row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableRow {
    /// The page.
    pub id: PageId,
    /// What the writer edits on its sheet (title, tags, aliases, field values…), also the
    /// `base` of a cell's save.
    pub meta: EditableMeta,
    /// Last change.
    pub updated: Timestamp,
    /// Manuscript pages naming it, by link or by title or alias (as `page.appearances`).
    pub scenes: u32,
    /// In the trash.
    pub trashed: bool,
}

/// The rows of one kind and the fields of its template.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindTable {
    /// The template's sheet fields, in order (empty without a template).
    pub fields: Vec<FieldDef>,
    /// Every page of the kind, trashed ones included, by title.
    pub rows: Vec<TableRow>,
}

/// Asks for the pages of `kind` as a table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikiTable {
    /// The kind, such as `character`.
    pub kind: KindKey,
}

impl Call for WikiTable {
    const NAME: &'static str = "wiki.table";
    type Reply = KindTable;
}
