//! Demo answer to `export.to_folder`: a browser writes no files.
//!
//! The workspace builds the real backup in the tab and the answer is how many files it holds.
//! `export.check` needs nothing here: the workspace answers it.

use serde_json::Value;
use wa_api::{
    ApiError, ExportBackup, ExportToFolder, ExportedFiles, Request, SessionState, decode_args,
    encode_reply,
};
use wa_domain::Timestamp;
use wa_workspace::{MemoryStore, Workspace};

use super::Demo;

/// Answers `export.to_folder` from the demo vault, while it is unlocked.
///
/// # Errors
/// As the app: no open vault, a path that is not full, or what the backup refuses.
pub fn to_folder(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    match demo.session {
        SessionState::Unlocked => {},
        SessionState::Locked => return Err(ApiError::Locked),
        SessionState::NoVault => return Err(ApiError::NoVault),
    }
    let workspace = demo
        .workspace
        .as_mut()
        .ok_or_else(|| ApiError::Storage("the demo world could not be built".to_owned()))?;
    counted(workspace, request, now)
}

/// The number of files the app would write; a path the app would refuse is refused.
fn counted(
    workspace: &mut Workspace<MemoryStore>,
    request: &Request,
    now: Timestamp,
) -> Result<Value, ApiError> {
    let call = decode_args::<ExportToFolder>(request)?;
    if !is_full_path(call.path.trim()) {
        return Err(ApiError::Invalid(
            "choose a folder by its full path, or one starting with ~/".to_owned(),
        ));
    }
    let backup = Request::new(&ExportBackup { scope: call.scope })?;
    let reply = workspace.handle(&backup, now)?;
    let exported: ExportedFiles =
        serde_json::from_value(reply).map_err(|err| ApiError::Invalid(err.to_string()))?;
    let files = u32::try_from(exported.files.len()).unwrap_or(u32::MAX);
    encode_reply::<ExportToFolder>(&files)
}

/// `/…`, `~`, `~/…` or a Windows drive such as `C:\…`.
fn is_full_path(path: &str) -> bool {
    let drive = path
        .get(1..3)
        .is_some_and(|sep| sep == ":\\" || sep == ":/");
    path.starts_with('/') || path == "~" || path.starts_with("~/") || drive
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
