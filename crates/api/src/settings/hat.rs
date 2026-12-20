//! The writing hat: Draft or Edit.

use serde::{Deserialize, Serialize};

/// Draft (only the text and its links) or Edit (every aid the writer turned on).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hat {
    /// Writing without distractions: lens, spelling, marks and cards hidden.
    Draft,
    /// Every aid shows, as the writer set it.
    #[default]
    Edit,
}
