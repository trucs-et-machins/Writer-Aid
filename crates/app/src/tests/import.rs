//! `import.from_folder`: an export folder read back into another vault, never into plain files.

use wa_api::{AllTitles, ApiError, ExportBackup, ExportToFolder, ImportFromFolder, ImportReport};
use wa_domain::ExportScope;
use wa_vault::fsx;

use super::{Device, contains, files_under};
use crate::session::import_folder::import_checked;

fn import(device: &Device, path: &str) -> Result<ImportReport, ApiError> {
    device.ask(&ImportFromFolder {
        path: path.to_owned(),
        parent: None,
        anyway: false,
    })
}

#[test]
fn an_export_imports_into_another_vault_and_stays_encrypted_there() {
    let (first, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    let path = out.path().join("backup");
    let path = path.to_str().unwrap().to_owned();
    let scope = ExportScope::Vault;
    first
        .ask(&ExportToFolder {
            path: path.clone(),
            scope,
        })
        .unwrap();
    fsx::write_atomic(&out.path().join("backup/Broken.md"), b"---\n").unwrap();
    let second = Device::created().0;
    let before = second.ask(&AllTitles).unwrap().len();
    let report = import(&second, &path).unwrap();
    assert!(report.pages > 0, "pages added");
    let after = second.ask(&AllTitles).unwrap().len();
    assert_eq!(
        after - before + 1,
        usize::try_from(report.pages).unwrap(),
        "as many, and the hidden dictionary page"
    );
    assert!(
        report.skipped.iter().any(|s| s.file == "Broken.md"),
        "the broken file is named"
    );
    let title = first.ask(&AllTitles).unwrap().into_iter().map(|t| t.title);
    let title = title.max_by_key(String::len).unwrap();
    let leaked = files_under(second.dir.path())
        .iter()
        .any(|(_, bytes)| contains(bytes, title.as_bytes()));
    assert!(!leaked, "no plain text in the app's folder");
}

#[test]
fn import_refuses_relative_paths_files_and_the_app_folder() {
    let (device, _words) = Device::created();
    let relative = import(&device, "relative/folder");
    assert!(
        matches!(relative, Err(ApiError::Invalid(_))),
        "{relative:?}"
    );
    let inside = device.manager.paths.root().to_str().unwrap().to_owned();
    let private = import(&device, &inside);
    assert!(matches!(private, Err(ApiError::Invalid(_))), "{private:?}");
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("a.md");
    fsx::write_atomic(&file, b"x").unwrap();
    let not_folder = import(&device, file.to_str().unwrap());
    assert!(
        matches!(not_folder, Err(ApiError::Invalid(_))),
        "{not_folder:?}"
    );
}

/// The page file of the first exported page (its id line), as text.
fn first_page_id(folder: &std::path::Path) -> String {
    let files = files_under(folder);
    let (_, bytes) = files
        .iter()
        .find(|(path, bytes)| {
            path.extension().is_some_and(|ext| ext == "md") && contains(bytes, b"\nid: \"")
        })
        .unwrap();
    let text = String::from_utf8_lossy(bytes).into_owned();
    let line = text
        .lines()
        .find(|line| line.starts_with("id: \""))
        .unwrap();
    line.trim_start_matches("id: \"")
        .trim_end_matches('"')
        .to_owned()
}

#[test]
fn a_backup_with_pins_imports_its_pages_and_leaves_the_pins_out_while_off() {
    let (first, _words) = Device::created();
    let out = tempfile::tempdir().unwrap();
    let folder = out.path().join("backup");
    let path = folder.to_str().unwrap().to_owned();
    first
        .ask(&ExportToFolder {
            path: path.clone(),
            scope: ExportScope::Vault,
        })
        .unwrap();
    let page = first_page_id(&folder);
    let pin = format!(
        r#"{{"pins":[{{"id":"00000000000000000000000009","map":"{page}","page":"{page}",
        "x":1,"y":1,"created":"2026-12-01T10:00:00.000Z","updated":"2026-12-01T10:00:00.000Z"}}]}}"#
    );
    fsx::write_atomic(&folder.join("writer-aid-pins.json"), pin.as_bytes()).unwrap();
    let manifest = folder.join("writer-aid-export.json");
    let text = std::fs::read_to_string(&manifest).unwrap();
    fsx::write_atomic(
        &manifest,
        text.replace("\"writer-aid-export\": 1", "\"writer-aid-export\": 2")
            .as_bytes(),
    )
    .unwrap();

    let second = Device::created().0;
    let before = second.ask(&AllTitles).unwrap().len();
    let call = ImportFromFolder {
        path,
        parent: None,
        anyway: false,
    };
    let report = import_checked(&second.manager, &call, false).unwrap();
    assert_eq!(
        (report.pins, report.pins_left_out),
        (0, 1),
        "the pin is named as left out"
    );
    assert!(
        report.pages > 0 && second.ask(&AllTitles).unwrap().len() > before,
        "pages imported"
    );
    let again = second.ask(&ExportBackup::default()).unwrap().files;
    assert!(
        again.iter().all(|(name, _)| name != "writer-aid-pins.json"),
        "no pin was created"
    );
}
