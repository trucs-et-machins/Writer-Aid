//! `import.from_folder`: reads a backup folder and adds its pages as new pages. The first
//! pins of a vault are checked against older devices before anything is written.

use wa_api::{ImportFiles, ImportFromFolder, ImportReport, Request};
use wa_domain::backup_has_pins;

use super::SessionManager;
use super::state::{outside_path, workspace_call};
use crate::attachments::first;
use crate::error::AppError;
use crate::import;
use crate::story_maps;

/// `import.from_folder`: pins are imported only while the switch is on.
pub(crate) fn import_from_folder(
    manager: &SessionManager,
    call: &ImportFromFolder,
) -> Result<ImportReport, AppError> {
    import_checked(manager, call, story_maps::PICTURES_ON)
}

/// The import itself, with the pin switch given.
///
/// # Errors
/// `OldDevices` when the first pins are refused (nothing written), or the import's own.
pub(crate) fn import_checked(
    manager: &SessionManager,
    call: &ImportFromFolder,
    with_pins: bool,
) -> Result<ImportReport, AppError> {
    let folder = outside_path(manager, &call.path)?;
    let read = import::read_folder(&folder)?;
    if with_pins && backup_has_pins(&read.files) {
        first::admit(manager, call.anyway)?;
    }
    let request = Request::new(&ImportFiles {
        files: read.files,
        parent: call.parent,
        with_pins,
    })?;
    let reply = workspace_call(manager, &request)?;
    let mut report: ImportReport =
        serde_json::from_value(reply).map_err(|_err| AppError::Malformed)?;
    report.skipped.extend(read.skipped);
    report.skipped.sort_by(|a, b| a.file.cmp(&b.file));
    log::info!(
        "imported {} pages and {} snapshots; {} files skipped",
        report.pages,
        report.snapshots,
        report.skipped.len()
    );
    Ok(report)
}
