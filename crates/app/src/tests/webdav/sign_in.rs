//! What is kept, where, and what a refused sign-in does.

use wa_api::{CheckForget, LockVault, SyncNow, SyncPhase, SyncProblem};
use wa_vault::{Format, KdfParams, rekey};

use super::fake::{Fake, PASSWORD, Style, USER};
use super::{connect, connect_as, reopen, words};
use crate::fence::Fence;
use crate::sync::{SignIn, carry_sign_in, webdav_file};
use crate::tests::join::{body, save, unlock};
use crate::tests::lineage::PAGE;
use crate::tests::{Device, PASSPHRASE, contains, files_under};

#[test]
fn two_devices_meet_and_nothing_about_the_account_is_readable_on_disk() {
    let fake = Fake::new(Style::Nextcloud);
    let (laptop, _words) = Device::created();
    connect(&laptop, &fake);
    let phone = Device::new(Fence::Dev);
    connect(&phone, &fake);
    unlock(&phone, PASSPHRASE).unwrap();
    save(&phone, PAGE, "Written on the phone.");
    assert_eq!(phone.ask(&SyncNow).unwrap().phase, SyncPhase::Idle);
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(body(&laptop, PAGE), "Written on the phone.");
    for device in [&laptop, &phone] {
        assert!(webdav_file(&device.manager.paths).is_file(), "sealed");
        for (path, bytes) in files_under(device.dir.path()) {
            for secret in [PASSWORD, USER, "dav.example"] {
                let plain = contains(&bytes, secret.as_bytes());
                assert!(!plain, "{secret} in {}", path.display());
            }
        }
    }
}

#[test]
fn a_lock_drops_the_account_and_an_unlock_opens_it_again() {
    let fake = Fake::new(Style::Apache);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    device.ask(&LockVault).unwrap();
    {
        let inner = device.manager.lock();
        assert!(inner.token.is_none() && inner.live.is_none(), "dropped");
    }
    unlock(&device, PASSPHRASE).unwrap();
    reopen(&device, &fake);
    save(&device, PAGE, "After the lock.");
    assert_eq!(device.ask(&SyncNow).unwrap().pending, 0, "sent");
}

#[test]
fn a_withdrawn_password_pauses_sync_until_the_writer_acts() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    "another".clone_into(&mut fake.server().password);
    let status = device.ask(&SyncNow).unwrap();
    assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
    assert_eq!(status.problem, Some(SyncProblem::SignIn));
    let tried = fake.server().wrong_tries;
    let asked = fake.server().requests.len();
    save(&device, PAGE, "Meanwhile.");
    device.manager.clock.advance(3_600_000);
    crate::sync::tick_sync(&device.manager);
    assert_eq!(fake.server().requests.len(), asked, "no try on its own");
    assert_eq!(tried, 1);
    let location = device.manager.lock().remote.location.clone();
    let wrong = connect_as(&device, &fake, PASSWORD).unwrap_err();
    assert!(words(wrong).contains("did not accept"), "still refused");
    let healed = connect_as(&device, &fake, "another").unwrap();
    assert_eq!((healed.phase, healed.pending), (SyncPhase::Idle, 0));
    let inner = device.manager.lock();
    assert_eq!(inner.remote.location, location, "known as the same place");
}

#[test]
fn a_refused_service_leaves_everything_as_it_was() {
    let (device, _words) = Device::created();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_str().unwrap().to_owned();
    let before = device.ask(&wa_api::ConnectFolder { path }).unwrap();
    let refused = connect_as(&device, &Fake::new(Style::Blind), PASSWORD).unwrap_err();
    assert!(words(refused).contains("overwrite a newer version"));
    let after = device.ask(&SyncNow).unwrap();
    assert_eq!(after.remote, before.remote, "still the folder");
    assert!(!webdav_file(&device.manager.paths).exists(), "nothing kept");
}

#[test]
fn a_re_key_carries_the_account_over() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    let root = tempfile::tempdir().unwrap();
    let to = device.manager.paths.of(Format::V3);
    let mut inner = device.manager.lock();
    let old = inner.session.unlocked_mut().unwrap().vault();
    let secret = secrecy::SecretString::from("a new synthetic passphrase");
    let made = rekey(
        old,
        &root.path().join("v3"),
        &secret,
        KdfParams::fast_insecure(),
    );
    let (new, _new_words) = made.unwrap();
    carry_sign_in(old, &new, &device.manager.paths, &to).unwrap();
    let opened = crate::sync::open_sign_in(&new, &to, wa_api::RemoteKind::WebDav);
    let Some(SignIn::WebDav(sign_in)) = opened.unwrap() else {
        panic!("not carried");
    };
    assert_eq!(sign_in.account.password(), PASSWORD);
}

#[test]
fn forgetting_asks_the_place_once_more() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    assert_eq!(device.ask(&CheckForget).unwrap().unsynced, 0, "all there");
    let id = wa_workspace::demo_page_id(PAGE);
    let path = format!("Writer Aid/v2/pages/{id}.wa");
    let old = fake.server().content(&path).unwrap();
    save(&device, PAGE, "Loses a race.");
    assert_eq!(device.ask(&SyncNow).unwrap().pending, 0, "sent");
    let ours = fake.server().content(&path).unwrap();
    fake.server().store(&path, &old);
    assert_eq!(device.ask(&CheckForget).unwrap().unsynced, 0);
    assert_eq!(fake.server().content(&path), Some(ours), "sent again first");
    fake.server().statuses.push_back(503);
    let check = device.ask(&CheckForget).unwrap();
    assert!(check.unsynced > 0, "not reached: not known to be safe");
}
