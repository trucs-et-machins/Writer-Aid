//! How the wiki's table of one kind looks on this device: column order, hidden columns, sort.
//! Keys only (columns are field keys), never titles or values.

use serde::{Deserialize, Serialize};
use wa_domain::FieldKey;

/// A column of the wiki table besides the title, which always comes first.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "column", content = "key", rename_all = "snake_case")]
pub enum Column {
    /// The page title (only as a sort).
    Title,
    /// A sheet field of the kind's template.
    Field(FieldKey),
    /// The page's tags.
    Tags,
    /// Manuscript pages naming it.
    Scenes,
    /// Last change.
    Edited,
}

/// A sort of the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSort {
    /// The column sorted by.
    pub column: Column,
    /// Largest, latest or last in the alphabet first.
    #[serde(default)]
    pub descending: bool,
}

/// The table of one kind; empty means the default (every column, template order, by title).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableView {
    /// Columns in the order the writer put them; columns not listed follow in their usual order.
    pub order: Vec<Column>,
    /// Columns the writer hid.
    pub hidden: Vec<Column>,
    /// The sort; `None` is by title.
    pub sort: Option<TableSort>,
}
