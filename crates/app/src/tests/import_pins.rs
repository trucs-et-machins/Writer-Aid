//! Importing a backup with pins, the switch on: older devices are asked about first, and a
//! hand-edited pin still reads after a reload.

use wa_api::{
    AllTitles, ApiError, ExportCheck, ExportToFolder, ImportFromFolder, ImportReport, LockVault,
};
use wa_domain::ExportScope;
use wa_vault::fsx;

use super::image_gate::{created_current, old_device};
use super::pin_first::{map_and_spot, pin, pin_files};
use super::{Device, PASSPHRASE, join};
use crate::error::AppError;
use crate::session::import_folder::import_checked;

/// A backup of a vault with three pins, in a new temporary folder.
fn backup() -> (tempfile::TempDir, String) {
    let (source, _words) = created_current();
    let (map, spot) = map_and_spot(&source);
    for _ in 0..3 {
        pin(&source, &map, &spot, false).expect("pinned");
    }
    let out = tempfile::tempdir().unwrap();
    let path = out.path().join("backup").to_str().unwrap().to_owned();
    source
        .ask(&ExportToFolder {
            path: path.clone(),
            scope: ExportScope::Vault,
        })
        .unwrap();
    (out, path)
}

/// The live pins the open vault reads.
fn live_pins(device: &Device) -> u32 {
    device.ask(&ExportCheck::default()).unwrap().pins
}

/// Imports the backup at `path` with the pin switch on.
fn import(device: &Device, path: &str, anyway: bool) -> Result<ImportReport, AppError> {
    let call = ImportFromFolder {
        path: path.to_owned(),
        parent: None,
        anyway,
    };
    import_checked(&device.manager, &call, true)
}

#[test]
fn an_older_device_refuses_the_import_and_writes_nothing() {
    let (_out, path) = backup();
    let (device, _words) = created_current();
    old_device(&device, "Old desk", Some("0.6.1"));
    let pages = device.ask(&AllTitles).unwrap().len();
    let pins = pin_files(&device);
    let refused = import(&device, &path, false);
    assert!(
        matches!(&refused, Err(AppError::Api(ApiError::OldDevices { devices })) if devices.len() == 1),
        "{refused:?}"
    );
    assert_eq!(device.ask(&AllTitles).unwrap().len(), pages, "no page");
    assert_eq!(pin_files(&device), pins, "no pin");
    let report = import(&device, &path, true).expect("passes with anyway");
    assert_eq!((report.pins, report.pins_off), (3, false));
    assert_eq!(pin_files(&device), pins + 3);
}

#[test]
fn a_hand_edited_pin_is_stored_so_it_reads_again() {
    let (out, path) = backup();
    let file = out.path().join("backup/writer-aid-pins.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
    json["pins"][0]["state"] = "gone".into();
    json["pins"][1]["note"] = "n".repeat(70_000).into();
    fsx::write_atomic(&file, json.to_string().as_bytes()).unwrap();
    let (device, _words) = created_current();
    let before = live_pins(&device);
    let report = import(&device, &path, false).expect("imported");
    assert_eq!(report.pins, 2, "the oversized one is left");
    assert!(
        report
            .skipped
            .iter()
            .any(|s| s.file == "writer-aid-pins.json"),
        "and named"
    );
    device.ask(&LockVault).unwrap();
    join::unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(live_pins(&device), before + 2, "both read back");
}
