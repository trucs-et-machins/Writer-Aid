//! Folders in a phone's shared storage (Android, ADR 0042): what the shell knows of the
//! phone, and the `folder.` calls. Nothing here needs Android, so tests run on any computer.

mod browse;
mod places;

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use wa_api::{
    ApiError, BrowseFolders, Call as _, GetStorageAccess, MakeFolder, Request, StorageAccess,
};
use wa_sync::{Gate, GatedFolder};

pub(crate) use self::places::sync_folder;
use crate::error::AppError;
use crate::session::{SessionManager, reply};

/// Why nothing is done when the phone does not say whether access is on.
const NO_ANSWER: &str = "the phone did not answer. Try again";
/// Why nothing is done while access is off.
const OFF: &str = "All files access is off for Writer Aid. Turn it on, then try again";
/// Why a folder cannot be used on an old phone.
const TOO_OLD: &str = "a folder needs Android 11 or newer";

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
            let Some(ask) = manager.phone.get() else {
                return Ok(StorageAccess::NotNeeded);
            };
            let storage = ask().ok_or_else(|| AppError::invalid(NO_ANSWER))?;
            Ok(storage.access)
        }),
        BrowseFolders::NAME => reply(request, |call: BrowseFolders| {
            browse::browse(manager, call.path.as_deref())
        }),
        MakeFolder::NAME => reply(request, |call: MakeFolder| {
            browse::make(manager, &call.inside, &call.name)
        }),
        _ => Err(ApiError::Unsupported("unknown folder call".to_owned())),
    }
}

/// The storages mounted, if access is on now.
fn volumes(ask: &AskPhone) -> Result<Vec<Volume>, AppError> {
    let storage = ask().ok_or_else(|| AppError::invalid(NO_ANSWER))?;
    match storage.access {
        StorageAccess::On => Ok(storage.volumes),
        StorageAccess::TooOld => Err(AppError::invalid(TOO_OLD)),
        StorageAccess::Off | StorageAccess::NotNeeded => Err(AppError::invalid(OFF)),
    }
}

/// Runs `work` on shared storage. Android hides files rather than refusing while access is
/// off, so what it found counts only if access was on before and after; `work` does not run
/// at all if it was off before.
fn looked<T>(
    ask: &AskPhone,
    work: impl FnOnce(&[Volume]) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let done = work(&volumes(ask)?);
    volumes(ask)?;
    done
}

/// The sync folder `folder` of a phone, which only reaches it while the phone says access is
/// on. The phone is asked at each use, so no use may happen under the session lock.
pub(crate) fn gated(ask: &AskPhone, folder: PathBuf) -> GatedFolder {
    let ask = Arc::clone(ask);
    GatedFolder::new(
        folder,
        Box::new(move || match ask().map(|storage| storage.access) {
            Some(StorageAccess::On) => Gate::Open,
            Some(StorageAccess::Off | StorageAccess::TooOld) => Gate::Closed,
            Some(StorageAccess::NotNeeded) | None => Gate::Unknown,
        }),
    )
}
