//! Quick capture and inbox triage.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::Call;
use crate::pages::PageSummary;

/// Saves a quick capture to the inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capture {
    /// The captured text; its first line becomes the title.
    pub text: String,
}

impl Call for Capture {
    const NAME: &'static str = "inbox.capture";
    type Reply = PageId;
}

/// Asks for the captures waiting in the inbox, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListInbox;

impl Call for ListInbox {
    const NAME: &'static str = "inbox.list";
    type Reply = Vec<PageSummary>;
}

/// Saves a capture without the vault's keys, sealed until the next unlock (ADR 0030).
///
/// While the vault is open it is filed in the inbox at once. Answered by the app shell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealCapture {
    /// The captured text; its first line becomes the title.
    pub text: String,
}

impl Call for SealCapture {
    const NAME: &'static str = "inbox.seal";
    type Reply = SealedInbox;
}

/// Asks what the sealed inbox holds. Works while locked; answered by the app shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSealedInbox;

impl Call for GetSealedInbox {
    const NAME: &'static str = "inbox.sealed";
    type Reply = SealedInbox;
}

/// The sealed inbox of this device, in counts only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedInbox {
    /// Whether a capture can be sealed now: this device was unlocked once since the update.
    pub ready: bool,
    /// Captures waiting for an unlock, encrypted on this device; without the unreadable ones.
    pub waiting: u32,
    /// Sealed captures the last unlock could not open or file; kept, and tried again at each.
    pub unreadable: u32,
    /// Those of `unreadable` that are damaged: only the writer removes them ([`DiscardDamaged`]).
    #[serde(default)]
    pub damaged: u32,
}

/// Deletes the damaged sealed captures for good, once the writer agreed to it.
///
/// Each is tried once more first; one that opens now is filed instead. Needs an open vault;
/// answered by the app shell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardDamaged;

impl Call for DiscardDamaged {
    const NAME: &'static str = "inbox.discard_damaged";
    type Reply = SealedInbox;
}

/// Where a filed capture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    /// Append the text to the end of the target page, then trash the capture.
    Append,
    /// Turn the capture into a note placed under the target page.
    AsChildNote,
}

/// Files a capture into a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCapture {
    /// The capture.
    pub capture: PageId,
    /// The page receiving it.
    pub target: PageId,
    /// How to file it.
    pub mode: FileMode,
}

impl Call for FileCapture {
    const NAME: &'static str = "inbox.file";
    type Reply = ();
}
