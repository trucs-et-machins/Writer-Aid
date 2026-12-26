//! The sealed inbox and the sync place (ADR 0030): a filed capture syncs like any page, sealed
//! files and the key file never do, and forget counts the waiting captures and leaves no file.

use std::path::Path;

use tempfile::TempDir;
use wa_api::{CheckForget, ConnectFolder, ForgetVault, SessionState};

use super::join::unlock;
use super::lineage::{pair, settle};
use super::rekey::sync;
use super::remote::Cloud;
use super::sealed::{CANARY, TEXT, captures, lock, seal, text_of, titles, was_files};
use super::{Device, PASSPHRASE, contains, files_under};

#[test]
fn a_filed_capture_reaches_the_other_device_and_no_sealed_file_syncs() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    lock(&phone);
    seal(&phone, TEXT).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    for device in [&phone, &laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    assert_eq!(titles(&laptop).len(), 1, "the capture reached the laptop");
    let id = captures(&laptop)[0].id;
    assert_eq!(text_of(&laptop, id), TEXT);
    for (path, bytes) in cloud.raw() {
        assert!(!path.contains("inbox"), "{path} is not synced");
        let sealed = Path::new(&path).extension().is_some_and(|ext| ext == "was");
        assert!(!sealed, "{path} is not synced");
        assert!(
            !contains(&bytes, CANARY.as_bytes()),
            "{path} holds the text"
        );
    }
}

#[test]
fn forget_counts_the_waiting_captures_and_leaves_no_sealed_file() {
    let remote = TempDir::new().unwrap();
    let (device, _words) = Device::created();
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path }).unwrap();
    lock(&device);
    let before = device.ask(&CheckForget).unwrap();
    seal(&device, "First waiting").unwrap();
    seal(&device, "Second waiting").unwrap();
    let after = device.ask(&CheckForget).unwrap();
    assert_eq!(
        after.unsynced,
        before.unsynced + 2,
        "waiting captures count as unsynced"
    );
    let refused = device.ask(&ForgetVault {
        confirm: "forget".to_owned(),
        lose_unsynced: false,
    });
    assert!(refused.is_err(), "unsynced work needs consent");
    assert_eq!(
        was_files(&device).len(),
        2,
        "still waiting after the refusal"
    );
    let gone = device
        .ask(&ForgetVault {
            confirm: "forget".to_owned(),
            lose_unsynced: true,
        })
        .unwrap();
    assert_eq!(gone.state, SessionState::NoVault);
    let left = files_under(device.dir.path())
        .into_iter()
        .any(|(file, _bytes)| file.extension().is_some_and(|ext| ext == "was"));
    assert!(!left, "no sealed file survives the forget");
}
