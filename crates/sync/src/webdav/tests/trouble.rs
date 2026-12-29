//! One refused file, a full service, a refused sign-in, folders that went.

use std::collections::BTreeMap;

use super::{connected, device, place};
use crate::testkit::{Replica, page};
use crate::webdav::Writing;
use crate::webdav::fake::Style;
use crate::{Expect, Remote as _, SyncError, Versioned};

#[test]
fn a_file_the_service_refuses_waits_and_the_others_go_on() {
    for (status, full) in [(403, false), (413, false), (507, true)] {
        let dir = tempfile::tempdir().unwrap();
        let fake = connected(Style::Nextcloud);
        let mut at = Versioned::new(place(&fake, Style::Nextcloud));
        let mut a = Replica::new(dir.path(), "a");
        a.settle(&mut at);
        a.edit(&page(1), "refused");
        a.edit(&page(2), "fine");
        let path = format!("Writer Aid/v2/{}", page(1));
        fake.server().refuse = BTreeMap::from([(path.clone(), status)]);
        let report = a.sync(&mut at).unwrap();
        assert_eq!(report.failed, [page(1)], "{status}: named");
        assert_eq!(report.uploaded, [page(2)], "{status}: the other went");
        assert_eq!(report.full, full, "{status}");
        fake.server().refuse.clear();
        a.settle(&mut at);
        assert!(
            fake.server().content(&path).is_some(),
            "{status}: sent later"
        );
    }
}

#[test]
fn nothing_is_sent_after_a_refused_sign_in() {
    let fake = connected(Style::Nextcloud);
    let mut at = place(&fake, Style::Nextcloud);
    "withdrawn".clone_into(&mut fake.server().password);
    for _ in 0..3 {
        assert!(matches!(at.list(), Err(SyncError::Auth)));
        assert!(matches!(at.get("v2/vault.json"), Err(SyncError::Auth)));
    }
    assert_eq!(fake.server().wrong_tries, 1);
}

#[test]
fn a_rate_limit_is_kept() {
    let fake = connected(Style::Nextcloud);
    let mut at = place(&fake, Style::Nextcloud);
    fake.server().statuses.push_back(429);
    fake.server().retry_after = Some(60);
    assert!(matches!(at.list(), Err(SyncError::Offline(_))));
    let asked = fake.server().requests.len();
    assert!(matches!(at.list(), Err(SyncError::Offline(_))));
    assert_eq!(fake.server().requests.len(), asked, "not asked again");
}

#[test]
fn folders_that_went_are_made_again() {
    for (style, writing) in [
        (Style::Nextcloud, Writing::Aside),
        (Style::Apache, Writing::Aside),
        (Style::Apache, Writing::Direct),
    ] {
        for gone in ["Writer Aid/tmp", "Writer Aid/v2"] {
            let fake = connected(style);
            fake.server().missing_parent = if style == Style::Apache { 403 } else { 409 };
            let mut at = device(&fake, writing, "a");
            at.put("v2/vault.json", b"h", &Expect::Absent).unwrap();
            fake.server().remove(gone);
            let mut tries =
                (0..3).map(|_| at.put(&format!("v2/{}", page(1)), b"x", &Expect::Absent));
            assert!(tries.any(|it| it.is_ok()), "{style:?} {writing:?} {gone}");
        }
    }
}

#[test]
fn a_place_that_went_is_never_made_again() {
    for writing in [Writing::Aside, Writing::Direct] {
        let fake = connected(Style::Apache);
        let mut at = device(&fake, writing, "a");
        let mut rev = at.put("v2/vault.json", b"h", &Expect::Absent).unwrap();
        fake.server().remove("Writer Aid");
        for _ in 0..3 {
            let sent = at.put("v2/vault.json", b"n", &Expect::Rev(rev.clone()));
            assert!(sent.is_err(), "{writing:?}");
            rev.push('0');
            let made = at.put(&page(1), b"n", &Expect::Absent);
            assert!(made.is_err(), "{writing:?}");
        }
        assert!(matches!(at.list(), Err(SyncError::Vanished)), "{writing:?}");
        assert!(fake.server().all().is_empty(), "{writing:?}");
    }
}
