//! `export.save_docx`: the standard manuscript written as one `.docx` file the writer chose.

use std::path::{Path, PathBuf};

use wa_api::{ManuscriptDocx, Request, SaveManuscript};
use wa_vault::fsx;

use super::{SessionManager, outside_path, state};
use crate::error::AppError;
use crate::export;
use crate::typed_path::is_within;

/// Writes the manuscript to `call.path` (`.docx` added when missing), outside the app's
/// own data and the sync folder, readable by the owner only on Unix.
pub(crate) fn save_docx(manager: &SessionManager, call: &SaveManuscript) -> Result<(), AppError> {
    let (folder, name) = split(&call.path)?;
    let folder = outside_path(manager, &folder)?;
    let sync_folder = manager.lock().remote.folder.clone();
    if sync_folder.is_some_and(|sync| is_within(&folder, &export::resolved(&sync))) {
        return Err(AppError::invalid("choose a place outside the sync folder"));
    }
    let request = Request::new(&ManuscriptDocx {
        root: call.root,
        style: call.style.clone(),
    })?;
    let reply = state::workspace_call(manager, &request)?;
    let bytes: Vec<u8> = serde_json::from_value(reply).map_err(|_err| AppError::Malformed)?;
    fsx::write_private(&folder.join(name), &bytes)?;
    log::info!("saved a manuscript as a plain .docx file");
    Ok(())
}

/// The folder and the file name of `path`, the name ending in `.docx`.
fn split(path: &str) -> Result<(String, String), AppError> {
    let path = Path::new(path);
    let invalid = || AppError::invalid("choose where to save the manuscript");
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid)?;
    let folder = path.parent().and_then(Path::to_str).ok_or_else(invalid)?;
    if folder.is_empty() {
        return Err(invalid());
    }
    let name = if PathBuf::from(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        name.to_owned()
    } else {
        format!("{name}.docx")
    };
    Ok((folder.to_owned(), name))
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn the_name_always_ends_in_docx() {
        let (folder, name) = split("/home/me/Salt.DOCX").unwrap();
        assert_eq!(
            (folder.as_str(), name.as_str()),
            ("/home/me", "Salt.DOCX"),
            "kept"
        );
        assert_eq!(split("/home/me/Salt").unwrap().1, "Salt.docx", "added");
        assert!(split("Salt.docx").is_err(), "no folder");
        assert!(split("").is_err(), "empty");
    }
}
