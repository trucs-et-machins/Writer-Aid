//! The darlings jar's preferences (ADR 0037).

use serde::{Deserialize, Serialize};

/// What the writer chose for the darlings jar on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CutPrefs {
    /// Long cuts are kept for a while.
    pub keep: bool,
    /// The writer was told about the jar, at the first cut.
    pub told: bool,
}

impl Default for CutPrefs {
    fn default() -> Self {
        Self {
            keep: true,
            told: false,
        }
    }
}
