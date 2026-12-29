//! What an independent review found (2026-12-29): trouble with one file must not stop the rest.

use std::collections::BTreeMap;

use super::{connected, device, place};
use crate::Versioned;
use crate::testkit::{Replica, page};
use crate::webdav::Writing;
use crate::webdav::fake::Style;

/// Real Nextcloud 35.0.4 answers 503 for good for one file it cannot read on its disk.
#[test]
fn one_page_the_server_cannot_read_does_not_stop_a_joining_device() {
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    for n in 1..5 {
        a.edit(&page(n), "text");
    }
    a.settle(&mut at);
    fake.server().refuse = BTreeMap::from([(format!("Writer Aid/v2/{}", page(1)), 503)]);
    let mut b = Replica::joining(dir.path(), "b");
    let mut last = None;
    for _ in 0..5 {
        last = Some(b.sync(&mut at));
    }
    let got: Vec<_> = (1..5).filter(|n| b.read(&page(*n)).is_some()).collect();
    assert_eq!(
        got,
        [2, 3, 4],
        "the other pages arrive; last round: {last:?}"
    );
}

#[test]
fn one_page_the_server_cannot_take_does_not_stop_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    a.settle(&mut at);
    for n in 1..5 {
        a.edit(&page(n), "text");
    }
    for status in [500, 503, 400, 422] {
        fake.server().refuse = BTreeMap::from([(format!("Writer Aid/v2/{}", page(1)), status)]);
        for _ in 0..5 {
            drop(a.sync(&mut at));
        }
        let sent = (2..5).filter(|n| {
            let path = format!("Writer Aid/v2/{}", page(*n));
            fake.server().content(&path).is_some()
        });
        assert_eq!(sent.count(), 3, "{status}: the other pages leave");
    }
}

#[test]
fn trouble_with_the_folder_for_uploads_does_not_stop_downloads() {
    for refusal in [None, Some(403), Some(507)] {
        let dir = tempfile::tempdir().unwrap();
        let fake = connected(Style::Nextcloud);
        let mut at_a = Versioned::new(device(&fake, Writing::Aside, "a"));
        let mut a = Replica::new(dir.path(), "a");
        let mut b = Replica::joining(dir.path(), "b");
        a.edit(&page(9), "old");
        a.settle(&mut at_a);
        b.settle(&mut Versioned::new(device(&fake, Writing::Aside, "b")));
        a.edit(&page(9), "new, written on a");
        a.settle(&mut at_a);
        let tmp = "Writer Aid/tmp";
        fake.server().remove(tmp);
        match refusal {
            None => fake.server().store(tmp, b"a file"),
            Some(status) => fake.server().refuse = BTreeMap::from([(tmp.to_owned(), status)]),
        }
        let mut at_b = Versioned::new(device(&fake, Writing::Aside, "b"));
        b.edit(&page(1), "b's own, which cannot leave");
        for _ in 0..4 {
            drop(b.sync(&mut at_b));
        }
        let arrived = b.text(&page(9));
        assert_eq!(arrived.as_deref(), Some("new, written on a"), "{refusal:?}");
    }
}

#[test]
fn a_listing_full_of_namespaces_is_refused_not_worked_through() {
    let names: Vec<String> = (0..16_000).map(|n| format!(r#" xmlns:a{n}="u""#)).collect();
    let body = format!(
        r#"<multistatus xmlns="DAV:"{}>{}</multistatus>"#,
        names.concat(),
        "<z:b/>".repeat(16_000)
    );
    crate::webdav::xml::entries(body.as_bytes()).unwrap_err();
}
