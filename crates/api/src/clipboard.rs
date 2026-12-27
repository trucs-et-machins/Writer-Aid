//! Copying: the shell puts text on the system clipboard, marked as sensitive (ADR 0034).

use serde::{Deserialize, Serialize};

use crate::Call;

/// Puts text on the system clipboard, asking clipboard histories and cloud clipboards to skip
/// it. Works in every session state; `Unsupported` where the system offers no such mark.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteClipboard {
    /// The plain text.
    pub text: String,
    /// The same with formatting, as an HTML fragment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
}

impl core::fmt::Debug for WriteClipboard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WriteClipboard").finish_non_exhaustive()
    }
}

impl Call for WriteClipboard {
    const NAME: &'static str = "clipboard.write";
    type Reply = ();
}
