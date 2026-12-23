//! What a fixture must decode to: its test-only secrets, the page to edit and its records.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use wa_domain::PageId;

/// What a fixture must decode to, and its test-only secrets.
#[derive(Serialize, Deserialize)]
pub(super) struct Expected {
    /// Each opens the vault: one keyslot each.
    pub(super) test_only_passphrases: Vec<String>,
    /// The words that open it.
    pub(super) test_only_recovery_words: Vec<String>,
    /// The text sealed in `secret.sealed`.
    pub(super) secret: String,
    /// The page to edit.
    pub(super) edit: PageId,
    /// Every record by vault path, stamp included; a blob by its size.
    pub(super) records: BTreeMap<String, Value>,
}
