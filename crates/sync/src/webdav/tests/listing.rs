//! Listings: whole or not at all, and only what belongs to this app.

use super::{connected, place};
use crate::testkit::{Replica, page};
use crate::webdav::fake::Style;
use crate::{Remote as _, SyncError, Versioned};

const GENERATION: &str = "0123456789abcdefghjkmnpqrs";

#[test]
fn lists_what_a_folder_place_lists() {
    let fake = connected(Style::Apache);
    let files = [
        "vault.json".to_owned(),
        "notes.txt".to_owned(),
        "v1/vault.json".to_owned(),
        "v2/vault.json".to_owned(),
        format!("v2/{}", page(1)),
        format!("v2/pages/{:026} (conflicted copy).wa", 1),
        "v2/other/x.wa".to_owned(),
        "v3/vault.json".to_owned(),
        format!("v3/{GENERATION}/vault.json"),
        format!("v3/{GENERATION}/{}", page(2)),
        "v4/vault.json".to_owned(),
        "V5/vault.json".to_owned(),
        "tmp/another-device".to_owned(),
    ];
    for file in &files {
        fake.server().store(&format!("Writer Aid/{file}"), b"x");
    }
    let listed = place(&fake, Style::Apache).list().unwrap();
    let named = |unreadable: bool| {
        let some = listed.iter().filter(|it| it.unreadable == unreadable);
        let mut names: Vec<_> = some.map(|it| it.path.clone()).collect();
        names.sort();
        names
    };
    let of = |numbers: &[usize]| {
        let mut wanted: Vec<_> = numbers.iter().map(|&n| files[n].clone()).collect();
        wanted.sort();
        wanted
    };
    assert_eq!(named(false), of(&[3, 4, 5, 7, 8, 9]), "ours");
    assert_eq!(named(true), of(&[0, 2, 10, 11]), "other formats, unread");
}

#[test]
fn a_listing_cut_short_or_foreign_stops_the_round_before_any_change() {
    let whole = r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/remote.php/webdav/Writer%20Aid/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
    let other = whole.replace("Writer%20Aid", "Elsewhere");
    let file = whole.replace("<d:collection/>", "");
    let replies = [whole.split_at(200).0, &other, &file, "<html></html>", ""];
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.settle(&mut at);
    let (here, there) = (a.files(), fake.server().all());
    for reply in replies {
        fake.server().raw_listing = Some(reply.as_bytes().to_vec());
        let round = a.sync(&mut at);
        assert!(
            matches!(round, Err(SyncError::Protocol(_))),
            "{reply}: {round:?}"
        );
        assert_eq!(
            (a.files(), fake.server().all()),
            (here.clone(), there.clone())
        );
    }
}

#[test]
fn an_empty_listing_of_a_known_place_stops_the_round() {
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    a.settle(&mut at);
    a.kept.starts = crate::testkit::Starts::Never;
    fake.server().remove("Writer Aid/v2");
    let round = a.sync(&mut at);
    assert!(matches!(round, Err(SyncError::Vanished)), "{round:?}");
    fake.server().remove("Writer Aid");
    let gone = a.sync(&mut at);
    assert!(matches!(gone, Err(SyncError::Vanished)), "{gone:?}");
}

#[test]
fn a_file_missing_from_a_listing_is_neither_deleted_nor_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.settle(&mut at);
    let path = format!("Writer Aid/v2/{}", page(1));
    let before = fake.server().tag(&path);
    fake.server().gap.insert(path.clone(), 1);
    a.sync(&mut at).unwrap();
    assert_eq!(a.text(&page(1)).as_deref(), Some("one"), "still here");
    assert_eq!(fake.server().tag(&path), before, "untouched there");
}

#[test]
fn a_header_that_is_just_being_replaced_does_not_look_like_a_lost_vault() {
    let dir = tempfile::tempdir().unwrap();
    let fake = connected(Style::Nextcloud);
    let mut at = Versioned::new(place(&fake, Style::Nextcloud));
    let mut a = Replica::new(dir.path(), "a");
    a.settle(&mut at);
    let header = "Writer Aid/v2/vault.json".to_owned();
    fake.server().gap.insert(header, 1);
    assert!(a.sync(&mut at).unwrap().is_empty(), "a quiet round");
}
