//! Folders in a phone's shared storage (Android, ADR 0042): what the shell knows of the
//! phone, and the `folder.` calls. Nothing here needs Android, so tests run on any computer.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use wa_api::{ApiError, Call as _, GetStorageAccess, Request, StorageAccess};

use crate::session::{SessionManager, reply};

/// Every call answered here starts like this; the shell answers `folder.pick` and
/// `folder.ask_access` before.
pub(crate) const PREFIX: &str = "folder.";

/// A storage of the phone: its own, or a memory card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Volume {
    /// Where it is mounted.
    pub(crate) path: PathBuf,
    /// What the phone calls it.
    pub(crate) name: String,
    /// Whether it can be taken out.
    pub(crate) removable: bool,
}

/// What the phone says of its shared storage, asked afresh each time.
#[derive(Clone, Debug)]
pub(crate) struct Storage {
    /// Whether this app may use it.
    pub(crate) access: StorageAccess,
    /// The storages mounted for reading and writing.
    pub(crate) volumes: Vec<Volume>,
}

/// Asks the phone; `None` when it does not answer in time. Must not be called while the
/// session lock is held: the answer comes from Android's main thread, which may wait for it.
pub(crate) type AskPhone = Arc<dyn Fn() -> Option<Storage> + Send + Sync>;

/// Answers one `folder.` call.
pub(crate) fn handle(manager: &SessionManager, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        GetStorageAccess::NAME => reply(request, |GetStorageAccess| {
            Ok(match manager.phone.get() {
                None => StorageAccess::NotNeeded,
                Some(ask) => ask().map_or(StorageAccess::Off, |storage| storage.access),
            })
        }),
        _ => Err(ApiError::Unsupported("unknown folder call".to_owned())),
    }
}
