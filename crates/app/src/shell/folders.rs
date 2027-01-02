//! Folder and file calls: a native picker on desktop for an empty path. On mobile only the
//! sync folder can be used, with a path the app's own browser gave; the rest is unsupported.

use tauri::AppHandle;
use wa_api::{
    ApiError, Call as _, ConnectFolder, ExportToFolder, ImportFromFolder, Request, SaveManuscript,
};

/// The request with an empty folder path replaced by the folder the writer picks.
#[cfg(desktop)]
pub(super) fn prepare(app: &AppHandle, request: Request) -> Result<Request, ApiError> {
    match request.name.as_str() {
        ConnectFolder::NAME
            if wa_api::decode_args::<ConnectFolder>(&request)?
                .path
                .is_empty() =>
        {
            Request::new(&ConnectFolder { path: pick(app)? })
        },
        ExportToFolder::NAME => {
            let mut call = wa_api::decode_args::<ExportToFolder>(&request)?;
            if !call.path.is_empty() {
                return Ok(request);
            }
            call.path = pick(app)?;
            Request::new(&call)
        },
        ImportFromFolder::NAME => {
            let mut call = wa_api::decode_args::<ImportFromFolder>(&request)?;
            if !call.path.is_empty() {
                return Ok(request);
            }
            call.path = pick(app)?;
            Request::new(&call)
        },
        SaveManuscript::NAME => {
            let mut call = wa_api::decode_args::<SaveManuscript>(&request)?;
            if !call.path.is_empty() {
                return Ok(request);
            }
            call.path = save_as(app, &call.name)?;
            Request::new(&call)
        },
        _ => Ok(request),
    }
}

/// Android: a sync folder needs a path (`folder.browse` gives it); export, import and save
/// have no folders to offer yet.
#[cfg(mobile)]
pub(super) fn prepare(_app: &AppHandle, request: Request) -> Result<Request, ApiError> {
    if request.name == ConnectFolder::NAME
        && wa_api::decode_args::<ConnectFolder>(&request)?
            .path
            .is_empty()
    {
        return Err(ApiError::Invalid("no folder was chosen".to_owned()));
    }
    let folder_calls = [
        ExportToFolder::NAME,
        ImportFromFolder::NAME,
        SaveManuscript::NAME,
    ];
    if folder_calls.contains(&request.name.as_str()) {
        return Err(ApiError::Unsupported(
            "folders are not available on this device yet".to_owned(),
        ));
    }
    Ok(request)
}

/// A folder from the native picker, or an error when the writer cancels.
#[cfg(desktop)]
fn pick(app: &AppHandle) -> Result<String, ApiError> {
    choose(app, "Choose a folder")?
        .ok_or_else(|| ApiError::Invalid("no folder was chosen".to_owned()))
}

/// A `.docx` path from the native save dialog, suggesting `name`; an error when cancelled.
#[cfg(desktop)]
fn save_as(app: &AppHandle, name: &str) -> Result<String, ApiError> {
    use tauri_plugin_dialog::DialogExt as _;
    let invalid = |reason: &str| ApiError::Invalid(reason.to_owned());
    let picked = app
        .dialog()
        .file()
        .set_title("Save the manuscript")
        .set_file_name(name)
        .add_filter("Word document", &["docx"])
        .blocking_save_file()
        .ok_or_else(|| invalid("no file was chosen"))?;
    let path = picked
        .into_path()
        .map_err(|_err| invalid("that place cannot be used"))?;
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| invalid("that file name cannot be used"))
}

/// Shows the native folder picker; `None` when cancelled. Blocks this worker thread,
/// never the main one.
#[cfg(desktop)]
pub(super) fn choose(app: &AppHandle, title: &str) -> Result<Option<String>, ApiError> {
    use tauri_plugin_dialog::DialogExt as _;
    let invalid = |reason: &str| ApiError::Invalid(reason.to_owned());
    let Some(picked) = app.dialog().file().set_title(title).blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_err| invalid("that folder cannot be used"))?;
    path.to_str()
        .map(|path| Some(path.to_owned()))
        .ok_or_else(|| invalid("that folder's name cannot be used"))
}

/// Android has no native folder picker: the app looks through folders itself.
#[cfg(mobile)]
pub(super) fn choose(_app: &AppHandle, _title: &str) -> Result<Option<String>, ApiError> {
    Err(ApiError::Unsupported(
        "folders are not available on this device yet".to_owned(),
    ))
}
