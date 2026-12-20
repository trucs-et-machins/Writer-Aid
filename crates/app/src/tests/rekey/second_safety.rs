//! A second re-key cut short, raced or forged (ADR 0020, WB-37): resumed with the new
//! passphrase, cancelled only before the switch, the loser follows the winner, and a forged
//! later generation never locks the writer out.

use secrecy::SecretString;
use serde_json::{Value, json};
use wa_api::StartRekey;
use wa_api::{ApiError, CancelRekey, GetRekey, GetSession, RekeyStep, ResumeRekey, SessionState};
use wa_sync::FORMAT3_DIR;
use wa_vault::{HEADER_FILE, Header, KdfParams, moved_stub_onward, rekey};

use super::super::Device;
use super::super::join::{body, save, unlock};
use super::super::lineage::{PAGE, pair, settle};
use super::super::remote::Cloud;
use super::flow::{confirm, start};
use super::second::{NEWER, follow, onward, start_again};
use super::{NEW, relock, sync};
use crate::fence::Fence;
use crate::paths::Slot;

/// Where the first generation keeps its header in a place.
pub(super) const FIRST: &str = "v3/vault.json";
/// Any later generation's header in a place.
const LATER: &str = "v3/*/vault.json";

/// Laptop and phone on the first generation, both open with [`NEW`].
pub(super) fn rekeyed_once(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = pair(cloud);
    save(&laptop, PAGE, "Synced before the second re-key.");
    settle(&[&laptop, &phone]);
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, cloud, NEW);
    sync(&laptop, cloud);
    (laptop, phone)
}

/// The later generation whose header waits in its own folder of the place.
fn waiting(cloud: &Cloud) -> wa_domain::VaultId {
    let all = cloud.raw().into_keys();
    let mut nested = all.filter_map(|path| {
        let rest = path.strip_prefix(&format!("{FORMAT3_DIR}/"))?;
        rest.strip_suffix(&format!("/{HEADER_FILE}"))?.parse().ok()
    });
    nested.next_back().expect("a later generation's header")
}

/// The `vault_id` and `key_check` of a header.
fn names(header: &[u8]) -> (String, String) {
    let json: Value = serde_json::from_slice(header).unwrap();
    let text = |key: &str| json[key].as_str().unwrap().to_owned();
    (text("vault_id"), text("key_check"))
}

#[test]
fn a_second_rekey_cut_short_resumes_with_the_new_passphrase() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    cloud.cut_after(12);
    assert!(start_again(&laptop).is_err(), "cut");
    assert_eq!(laptop.ask(&GetRekey).unwrap().step, RekeyStep::Copying);
    cloud.heal();
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, NEW).unwrap();
    assert_eq!(
        laptop.manager.paths.slot(),
        Slot::V3,
        "still the first generation"
    );
    assert_eq!(
        laptop.ask(&GetRekey).unwrap().step,
        RekeyStep::Copying,
        "remembered"
    );
    let wrong = laptop.ask(&ResumeRekey {
        new: NEW.to_owned(),
    });
    assert!(matches!(wrong, Err(ApiError::BadSecret)), "{wrong:?}");
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    let done = laptop
        .ask(&ResumeRekey {
            new: NEWER.to_owned(),
        })
        .unwrap();
    assert_eq!(done.step, RekeyStep::Words);
    confirm(&laptop);
    follow(&phone, &cloud, NEWER);
    assert_eq!(body(&phone, PAGE), "Synced before the second re-key.");
}

#[test]
fn before_the_switch_a_second_rekey_cancels_and_changes_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let first = cloud.raw()[FIRST].clone();
    cloud.cut_after_put(LATER);
    assert!(start_again(&laptop).is_err(), "cut before the switch");
    assert_eq!(
        laptop.ask(&GetRekey).unwrap().step,
        RekeyStep::Finishing,
        "recorded"
    );
    assert!(
        laptop.ask(&CancelRekey).is_err(),
        "offline, nobody can tell"
    );
    cloud.heal();
    let status = laptop.ask(&CancelRekey).unwrap();
    assert_eq!(status.step, RekeyStep::Idle);
    assert_eq!(cloud.raw()[FIRST], first, "the first generation stays");
    relock(&laptop, NEW).unwrap();
    sync(&phone, &cloud);
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_none(),
        "nothing to follow"
    );
}

#[test]
fn after_the_switch_a_second_rekey_only_resumes_even_after_a_crash() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    cloud.cut_after_put(LATER);
    assert!(start_again(&laptop).is_err(), "cut");
    cloud.heal();
    let first = Header::parse(&cloud.raw()[FIRST]).unwrap();
    let stub = moved_stub_onward(&first, waiting(&cloud)).unwrap();
    cloud.store_raw(FIRST, &stub);
    let refused = laptop.ask(&CancelRekey).unwrap_err();
    assert!(refused.to_string().contains("resume"), "{refused}");
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, NEW).unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    assert_eq!(laptop.ask(&GetRekey).unwrap().step, RekeyStep::Finishing);
    assert!(laptop.ask(&CancelRekey).is_err(), "still no cancel");
    let done = laptop
        .ask(&ResumeRekey {
            new: NEWER.to_owned(),
        })
        .unwrap();
    assert_eq!(done.step, RekeyStep::Words);
    confirm(&laptop);
    assert_eq!(laptop.manager.paths.slot(), Slot::Later(onward(&cloud)));
    follow(&phone, &cloud, NEWER);
    assert_eq!(body(&phone, PAGE), "Synced before the second re-key.");
}

#[test]
fn the_loser_of_two_second_rekeys_follows_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let mine = "the phone's own synthetic passphrase";
    cloud.cut_after_put(LATER);
    let call = StartRekey {
        current: NEW.to_owned(),
        new: mine.to_owned(),
    };
    assert!(phone.ask(&call).is_err(), "staged and sent, not switched");
    cloud.heal();
    start_again(&laptop).unwrap();
    confirm(&laptop);
    let lost = phone
        .ask(&ResumeRekey {
            new: mine.to_owned(),
        })
        .unwrap_err();
    assert!(lost.to_string().contains("first"), "{lost}");
    assert_eq!(
        phone.ask(&GetRekey).unwrap().step,
        RekeyStep::Idle,
        "dropped"
    );
    sync(&phone, &cloud);
    assert!(phone.ask(&GetSession).unwrap().rekeyed.is_some(), "noticed");
    relock(&phone, NEWER).unwrap();
    assert_eq!(
        phone.manager.paths.slot(),
        Slot::Later(onward(&cloud)),
        "the winner"
    );
    sync(&phone, &cloud);
    assert_eq!(body(&phone, PAGE), "Synced before the second re-key.");
}

#[test]
fn a_forged_later_generation_never_locks_the_writer_out() {
    let cloud = Cloud::default();
    let (_laptop, phone) = rekeyed_once(&cloud);
    let (ours_id, ours_check) = names(&cloud.raw()[FIRST]);
    let (stranger, _words) = Device::created();
    let scratch = tempfile::tempdir().unwrap();
    let (once, twice) = (scratch.path().join("a"), scratch.path().join("b"));
    let fast = KdfParams::fast_insecure();
    let mut inner = stranger.manager.lock();
    let old = inner.session.unlocked_mut().unwrap().vault();
    let (middle, _w) = rekey(old, &once, &SecretString::from(NEW), fast).unwrap();
    rekey(&middle, &twice, &SecretString::from(NEWER), fast).unwrap();
    drop(inner);
    let (their_id, their_check) = names(&std::fs::read(once.join(HEADER_FILE)).unwrap());
    let forged = std::fs::read_to_string(twice.join(HEADER_FILE)).unwrap();
    let forged = forged
        .replace(&their_id, &ours_id)
        .replace(&their_check, &ours_check);
    let (fake, _check) = names(forged.as_bytes());
    cloud.store_raw(
        &format!("{FORMAT3_DIR}/{fake}/{HEADER_FILE}"),
        forged.as_bytes(),
    );
    let stub = json!({"format": 3, "moved": format!("v3/{fake}"), "vault_id": ours_id, "key_check": ours_check});
    cloud.store_raw(FIRST, &serde_json::to_vec(&stub).unwrap());
    sync(&phone, &cloud);
    assert_eq!(phone.state(), SessionState::Unlocked, "never locked out");
    assert!(
        phone.ask(&GetSession).unwrap().rekeyed.is_some(),
        "it only says so"
    );
    let wrong = relock(&phone, NEWER).unwrap_err();
    assert!(matches!(wrong, ApiError::BadSecret), "{wrong:?}");
    relock(&phone, NEW).unwrap();
    assert_eq!(phone.manager.paths.slot(), Slot::V3, "still the copy here");
}
