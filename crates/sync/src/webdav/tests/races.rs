//! Two writers at once, on a server that checks first and writes later.

use super::{connected, device};
use crate::testkit::{Replica, built, page, text};
use crate::webdav::Writing;
use crate::webdav::fake::{Change, Fake, Style};
use crate::{Expect, Remote as _, SyncError, Versioned};

/// The place path of test page 1.
fn there() -> String {
    format!("Writer Aid/v2/{}", page(1))
}

/// Every page text of a device.
fn texts(device: &Replica) -> Vec<String> {
    let files = device.files();
    let pages = files.iter().filter(|(path, _)| path.starts_with("pages/"));
    pages.map(|(_, bytes)| text(bytes)).collect()
}

/// Two devices that agree on page 1.
fn agreed(fake: &Fake, dir: &std::path::Path) -> (Replica, Replica) {
    let (mut a, mut b) = (Replica::new(dir, "a"), Replica::new(dir, "b"));
    a.edit(&page(1), "old");
    a.settle(&mut Versioned::new(device(fake, Writing::Aside, "a")));
    b.settle(&mut Versioned::new(device(fake, Writing::Aside, "b")));
    (a, b)
}

#[test]
fn whoever_loses_a_race_keeps_its_text_and_both_end_up_everywhere() {
    for ours_on_top in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let fake = connected(Style::Nextcloud);
        let (mut a, mut b) = agreed(&fake, dir.path());
        let mut at_a = Versioned::new(device(&fake, Writing::Aside, "a"));
        let mut at_b = Versioned::new(device(&fake, Writing::Aside, "b"));
        a.edit(&page(1), "from a");
        b.edit(&page(1), "from b");
        let theirs = Change::Store(there(), b.read(&page(1)).unwrap());
        if ours_on_top {
            fake.server().between.push_back(theirs);
        } else {
            fake.server().after.push_back(theirs);
            fake.server().lying_tag = true;
        }
        a.sync(&mut at_a).unwrap();
        for _ in 0..4 {
            b.settle(&mut at_b);
            a.settle(&mut at_a);
        }
        for device in [&a, &b] {
            let texts = texts(device);
            for owed in ["from a", "from b"] {
                assert!(
                    texts.iter().any(|it| it == owed),
                    "{ours_on_top}: {texts:?}"
                );
            }
        }
    }
}

#[test]
fn the_revision_of_another_writers_version_is_never_answered() {
    for style in [Style::Nextcloud, Style::Apache] {
        let fake = connected(style);
        let mut at = device(&fake, Writing::Aside, "a");
        let rev = at.put("v2/vault.json", b"old", &Expect::Absent).unwrap();
        let file = "Writer Aid/v2/vault.json".to_owned();
        let theirs = Change::Store(file.clone(), b"theirs".to_vec());
        fake.server().after.push_back(theirs);
        fake.server().lying_tag = true;
        let told = at.put("v2/vault.json", b"ours", &Expect::Rev(rev));
        assert!(matches!(told, Err(SyncError::Conflict(_))), "{told:?}");
        assert_eq!(
            fake.server().content(&file).as_deref(),
            Some(&b"theirs"[..])
        );
    }
}

#[test]
fn a_reply_lost_on_the_way_costs_nothing() {
    for method in ["PUT", "MOVE", "DELETE", "MKCOL"] {
        let dir = tempfile::tempdir().unwrap();
        let fake = connected(Style::Nextcloud);
        let (mut a, mut b) = agreed(&fake, dir.path());
        let mut at_a = Versioned::new(device(&fake, Writing::Aside, "a"));
        a.edit(&page(1), "new");
        fake.server().lost_on = Some(method);
        match a.sync(&mut at_a) {
            Ok(_) | Err(SyncError::Offline(_)) => {},
            Err(err) => panic!("{method}: {err:?}"),
        }
        a.settle(&mut at_a);
        b.settle(&mut Versioned::new(device(&fake, Writing::Aside, "b")));
        assert_eq!(texts(&b), ["new"], "{method}: no copy, no loss");
    }
}

#[test]
fn an_upload_that_stops_halfway_leaves_the_old_file() {
    let fake = connected(Style::Nextcloud);
    let mut at = device(&fake, Writing::Aside, "a");
    let old = built("old", None);
    let rev = at.put("v2/vault.json", &old, &Expect::Absent).unwrap();
    fake.server().lost_on = Some("PUT");
    let cut = at.put("v2/vault.json", b"new", &Expect::Rev(rev));
    let waits = matches!(&cut, Err(SyncError::Unreadable { path, reason: _reason }) if path == "v2/vault.json");
    assert!(waits, "only that file waits: {cut:?}");
    let held = fake.server().content("Writer Aid/v2/vault.json");
    assert_eq!(held, Some(old), "whole");
    let aside = || {
        let all = fake.server().all();
        all.keys().filter(|it| it.contains("/tmp/")).count()
    };
    fake.server()
        .store("Writer Aid/tmp/b-1", b"another device's");
    assert_eq!(aside(), 2, "the upload waits aside");
    let _entries = device(&fake, Writing::Aside, "a").list().unwrap();
    assert_eq!(aside(), 1, "the next session removes its own");
}
