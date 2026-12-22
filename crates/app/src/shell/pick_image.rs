//! `image.pick`: the native picture picker, then the chosen file read and checked (ADR 0028).
//!
//! The vault is checked before the picker opens and again after it, so a lock during the dialog
//! or the read drops the bytes. No session lock is held while the dialog or the read runs.

pub(crate) mod read;

use serde_json::Value;
use tauri::{AppHandle, Wry};
use wa_api::{ApiError, ImagePick, PickImage, Request, decode_args, encode_reply};
use wa_vault::Zeroizing;

use crate::session::{SessionManager, picked};

/// Answers `image.pick`.
pub(super) fn answer(
    app: &AppHandle,
    manager: &SessionManager,
    request: &Request,
) -> Result<Value, ApiError> {
    decode_args::<PickImage>(request)?;
    let reply = run(manager, || choose(app))?;
    encode_reply::<PickImage>(&reply)
}

/// The pick: `choose` shows the picker and reads the file (`None` when cancelled), then the
/// picture is held if the same vault is still open.
pub(crate) fn run(
    manager: &SessionManager,
    choose: impl FnOnce() -> Result<Option<Zeroizing<Vec<u8>>>, ApiError>,
) -> Result<ImagePick, ApiError> {
    let mark = picked::open_mark(manager)?;
    match choose()? {
        None => {
            picked::still_open(manager, mark)?;
            Ok(ImagePick::Cancelled)
        },
        Some(bytes) => Ok(ImagePick::Picked {
            token: picked::hold_picture(manager, mark, bytes)?,
        }),
    }
}

/// Registers the file plugin on Android, whose picker returns content addresses. Desktop
/// registers nothing: the picked file is read with the standard library.
#[cfg(target_os = "android")]
pub(super) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder.plugin(tauri_plugin_fs::init())
}

/// Nothing to register off Android.
#[cfg(not(target_os = "android"))]
pub(super) const fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
}

/// The native picture picker; `None` when cancelled.
fn picker(app: &AppHandle) -> Option<tauri_plugin_dialog::FilePath> {
    use tauri_plugin_dialog::DialogExt as _;
    app.dialog()
        .file()
        .set_title("Choose a picture")
        .add_filter("Pictures", &["jpg", "jpeg", "png", "webp"])
        .blocking_pick_file()
}

/// Shows the picker and reads the file on desktop; a content address is refused.
#[cfg(not(target_os = "android"))]
fn choose(app: &AppHandle) -> Result<Option<Zeroizing<Vec<u8>>>, ApiError> {
    use tauri_plugin_dialog::FilePath;
    let Some(picked) = picker(app) else {
        return Ok(None);
    };
    match picked {
        FilePath::Path(path) => read::from_path(&path).map(Some).map_err(ApiError::Picture),
        FilePath::Url(_) => Err(ApiError::Picture(wa_api::PictureRefusal::Unreadable)),
    }
}

/// Shows the picker and reads the file on Android, a content address through the file
/// plugin's descriptor (no copy, no base64).
#[cfg(target_os = "android")]
fn choose(app: &AppHandle) -> Result<Option<Zeroizing<Vec<u8>>>, ApiError> {
    use tauri_plugin_dialog::FilePath;
    use tauri_plugin_fs::{FsExt as _, OpenOptions};
    let Some(picked) = picker(app) else {
        return Ok(None);
    };
    let mut options = OpenOptions::new();
    options.read(true);
    let read = match picked {
        FilePath::Path(path) => read::from_path(&path),
        address => {
            let file = app
                .fs()
                .open(address, options)
                .map_err(|_err| ApiError::Picture(wa_api::PictureRefusal::Unreadable))?;
            read::from_file(file)
        },
    };
    read.map(Some).map_err(ApiError::Picture)
}
