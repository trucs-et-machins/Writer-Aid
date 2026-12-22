//! The device check on the first picture or pin of a vault: an older device is named and
//! refuses with no write, the token waits, "import anyway" is remembered per vault id, and a
//! later device is not asked. Older devices are written into the test vault as device files.

use std::fs;

use wa_api::{ApiError, GetImage, ImportImage, OldDevice};
use wa_domain::{
    DeviceId, DeviceState, Extra, Id, PageId, Pin, PinId, PinRecord, Timestamp, VaultId,
};
use wa_vault::ObjectKind;
use wa_workspace::Store as _;

use super::Device;
use super::image_import::{blob_count, import_now, pick, png};
use crate::attachments::calls::{get, import, old_builds};
use crate::error::AppError;

/// Makes every other device of the synthetic vault current, so only the test's own old devices
/// are listed: the demo vault comes with older devices of its own.
pub(super) fn others_current(device: &Device) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().expect("open");
    for row in open.workspace.devices().list().devices {
        if row.this_device {
            continue;
        }
        let mut state = DeviceState::new(row.id, row.name);
        state.build = Some("0.7.0".to_owned());
        open.workspace
            .store_mut()
            .put_device(&state)
            .expect("written");
        open.workspace.apply_device(state);
    }
}

/// A development device with a new demo vault whose other devices are all current.
pub(super) fn created_current() -> (Device, Vec<String>) {
    let (device, words) = Device::created();
    others_current(&device);
    (device, words)
}

/// Writes a device file named `name` with `build` into the open vault, as another device would.
fn old_device(device: &Device, name: &str, build: Option<&str>) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().expect("open");
    let id = DeviceId::random().expect("random");
    let mut state = DeviceState::new(id, name.to_owned());
    state.build = build.map(str::to_owned);
    open.workspace
        .store_mut()
        .put_device(&state)
        .expect("written");
    open.workspace.apply_device(state);
}

/// Imports a picture with the given `anyway` choice, through the inner function.
fn import_with_choice(device: &Device, token: String, anyway: bool) -> Result<(), AppError> {
    import(&device.manager, &ImportImage { token, anyway }).map(|_imported| ())
}

/// Writes a live pin record into the open vault.
fn live_pin(device: &Device) {
    let id = PinId::random().expect("random");
    let pin = Pin {
        id,
        map: PageId::random().expect("random"),
        page: PageId::random().expect("random"),
        x: 1,
        y: 1,
        label: "a place".to_owned(),
        conflict: false,
        created: Timestamp::from_millis(1),
        updated: Timestamp::from_millis(1),
        extra: Extra::new(),
    };
    let bytes = serde_json::to_vec(&PinRecord::Live(Box::new(pin))).expect("encodes");
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().expect("open").vault();
    vault
        .write(
            ObjectKind::Pin,
            &Id::<()>::from_bytes(*id.as_bytes()),
            &bytes,
        )
        .expect("written");
}

#[test]
fn an_older_device_refuses_the_first_picture_and_writes_nothing() {
    let (device, _words) = created_current();
    old_device(&device, "Old desk", Some("0.6.1"));
    let token = pick(&device, png());
    let refused = import(
        &device.manager,
        &ImportImage {
            token: token.clone(),
            anyway: false,
        },
    )
    .expect_err("an older device refuses");
    let AppError::Api(ApiError::OldDevices { devices }) = refused else {
        panic!("the refusal names the devices");
    };
    assert_eq!(
        devices,
        vec![OldDevice {
            name: "Old desk".to_owned(),
            build: Some("0.6.1".to_owned()),
        }]
    );
    assert_eq!(blob_count(&device), 0, "nothing written");
    import_with_choice(&device, token, true).expect("the token still waits for the answer");
    assert_eq!(blob_count(&device), 1, "written after the answer");
}

#[test]
fn this_device_on_an_old_build_is_never_listed() {
    let (device, _words) = created_current();
    import_now(&device);
    assert_eq!(old_builds(&device.manager).expect("listed"), Vec::new());
}

#[test]
fn old_builds_names_the_older_devices_and_not_the_current_ones() {
    let (device, _words) = created_current();
    old_device(&device, "Old phone", None);
    old_device(&device, "New desk", Some("0.7.0"));
    let listed = old_builds(&device.manager).expect("listed");
    assert_eq!(
        listed,
        vec![OldDevice {
            name: "Old phone".to_owned(),
            build: None,
        }]
    );
}

#[test]
fn a_remembered_choice_passes_for_its_own_vault_only() {
    let (device, _words) = created_current();
    old_device(&device, "Old phone", Some("0.6.1"));
    let vault = {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        open.vault().vault_id()
    };
    let other = VaultId::from_bytes([9; 16]);
    device.manager.lock().settings.import_anyway.push(other);
    assert_eq!(old_builds(&device.manager).expect("listed").len(), 1);
    device.manager.lock().settings.import_anyway = vec![vault];
    assert_eq!(old_builds(&device.manager).expect("listed"), Vec::new());
    let token = pick(&device, png());
    import_with_choice(&device, token, false).expect("passes for this vault");
}

#[test]
fn anyway_is_remembered_and_the_settings_file_holds_only_the_vault_id() {
    let (device, _words) = created_current();
    old_device(&device, "Old phone", Some("0.6.1"));
    let token = pick(&device, png());
    import_with_choice(&device, token, true).expect("imported anyway");
    let vault = {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        open.vault().vault_id()
    };
    let inner = device.manager.lock();
    assert_eq!(inner.settings.import_anyway, vec![vault], "remembered");
    drop(inner);
    let saved = fs::read_to_string(device.manager.paths.settings()).expect("settings written");
    assert!(saved.contains(&vault.to_string()), "the vault id is kept");
    assert!(!saved.contains("Old phone"), "no device name is kept");
    assert!(!saved.contains("0.6.1"), "no build is kept");
}

#[test]
fn a_device_that_joins_after_the_first_picture_is_not_asked() {
    let (device, _words) = created_current();
    import_now(&device);
    old_device(&device, "Late phone", Some("0.6.1"));
    assert_eq!(old_builds(&device.manager).expect("listed"), Vec::new());
    let token = pick(&device, png());
    import_with_choice(&device, token, false).expect("no question once a picture exists");
    assert_eq!(blob_count(&device), 2);
}

#[test]
fn a_failing_settings_write_keeps_the_import() {
    let (device, _words) = created_current();
    old_device(&device, "Old phone", Some("0.6.1"));
    let settings = device.manager.paths.settings();
    let _removed = fs::remove_file(&settings);
    fs::create_dir_all(&settings).expect("a folder where the settings file goes");
    let token = pick(&device, png());
    let imported = import(
        &device.manager,
        &ImportImage {
            token,
            anyway: true,
        },
    )
    .expect("the picture is kept though the settings write fails");
    assert_eq!(blob_count(&device), 1, "the blob is there");
    get(&device.manager, &GetImage { id: imported.id }).expect("and reads back");
    assert!(
        device.manager.lock().settings.import_anyway.is_empty(),
        "the choice is not remembered when it could not be saved"
    );
}

#[test]
fn a_live_pin_counts_as_the_first_picture() {
    let (device, _words) = created_current();
    old_device(&device, "Old phone", Some("0.6.1"));
    live_pin(&device);
    let token = pick(&device, png());
    import_with_choice(&device, token, false).expect("a live pin is a picture already");
}

#[test]
fn old_builds_without_an_open_vault_is_locked() {
    let device = Device::new(crate::fence::Fence::Dev);
    assert!(matches!(
        old_builds(&device.manager),
        Err(AppError::Api(ApiError::Locked))
    ));
}
