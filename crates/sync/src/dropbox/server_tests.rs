//! What the real server does and a simple stand-in would not: names without case, folders
//! that outlive their files, listings that change while they are read, and rate limits.

use std::time::{Duration, Instant};

use super::api::LIST_CONTINUE;
use super::fake::{APP_KEY, Change, Fake};
use super::{DropboxRemote, RefreshToken};
use crate::testkit::{Replica, page};
use crate::{Expect, Remote as _, RemoteEntry, SyncError, Versioned};

const FIRST: &str = "/v2/pages/00000000000000000000000001.wa";
const LAST: &str = "/v2/pages/00000000000000000000000005.wa";

fn connect(fake: &Fake) -> Versioned<DropboxRemote<Fake>> {
    let refresh = RefreshToken::new("refresh-0".to_owned());
    Versioned::new(DropboxRemote::new(fake.clone(), APP_KEY, refresh))
}

/// A folder of five pages, more than one listing page.
fn five_pages() -> Fake {
    let fake = Fake::new();
    for n in 1..=5 {
        fake.server()
            .store(&format!("/v2/{}", page(n)), b"old", "r1");
    }
    fake
}

/// The listed revisions by path, in the order listed.
fn listed(fake: &Fake) -> Vec<(String, String)> {
    let entries = connect(fake).list().unwrap().into_iter();
    entries.map(|entry| (entry.path, entry.rev)).collect()
}

fn pages(numbers: &[usize]) -> Vec<String> {
    numbers.iter().map(|&n| page(n)).collect()
}

fn paths(entries: Vec<(String, String)>) -> Vec<String> {
    entries.into_iter().map(|(path, _)| path).collect()
}

fn continued(fake: &Fake) -> usize {
    let server = fake.server();
    let follow_ups = server
        .requests
        .iter()
        .filter(|(url, _)| url == LIST_CONTINUE);
    follow_ups.count()
}

#[test]
fn names_that_differ_only_in_case_are_one_file() {
    let fake = Fake::new();
    fake.server()
        .store(&format!("/V2/Pages/{:026}.WA", 1), b"theirs", "r1");
    let mut remote = connect(&fake);
    let entry = RemoteEntry {
        path: page(1),
        rev: "r1".to_owned(),
        size: 6,
        unreadable: false,
    };
    assert_eq!(remote.list().unwrap(), [entry], "listed under our name");
    assert_eq!(remote.get(&page(1)).unwrap().0, b"theirs", "found");
    let again = remote.put(&page(1), b"ours", &Expect::Absent);
    assert!(
        matches!(again, Err(SyncError::Conflict(_))),
        "never a second file: {again:?}"
    );
    let rev = remote.put(&page(1), b"ours", &Expect::Rev("r1".to_owned()));
    remote.delete(&page(1), &rev.unwrap()).unwrap();
    assert!(remote.list().unwrap().is_empty(), "one file, now gone");
}

#[test]
fn a_folder_that_lost_its_files_is_empty_and_never_a_reason_to_change_anything() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new();
    let mut remote = connect(&fake);
    let mut laptop = Replica::new(dir.path(), "a");
    laptop.edit(&page(1), "chapter one");
    laptop.sync(&mut remote).unwrap();
    for entry in remote.list().unwrap() {
        remote.delete(&entry.path, &entry.rev).unwrap();
    }
    assert!(remote.list().unwrap().is_empty(), "an empty folder answers");
    let before = laptop.files();
    let round = laptop.sync(&mut remote);
    assert!(matches!(round, Err(SyncError::Vanished)), "{round:?}");
    assert!(laptop.files() == before, "nothing was deleted here");
    assert!(remote.list().unwrap().is_empty(), "or uploaded there");
}

#[test]
fn a_path_listed_on_two_pages_is_one_file() {
    assert_eq!(paths(listed(&five_pages())), pages(&[1, 2, 3, 4, 5]));
}

#[test]
fn a_file_written_while_it_is_listed_has_its_new_revision() {
    let fake = five_pages();
    let write = Change::Write(FIRST, b"newer");
    fake.server().meanwhile.extend([write]);
    let found = listed(&fake);
    let rev = fake.server().files[FIRST].rev.clone();
    assert_ne!(rev, "r1", "written again");
    assert_eq!(found[0], (page(1), rev), "the later entry counts");
    assert_eq!(paths(found), pages(&[1, 2, 3, 4, 5]), "each once");
}

#[test]
fn a_file_deleted_while_it_is_listed_is_not_there() {
    let fake = five_pages();
    let delete = Change::Delete(FIRST);
    fake.server().meanwhile.extend([delete]);
    assert_eq!(paths(listed(&fake)), pages(&[2, 3, 4, 5]));
}

#[test]
fn a_file_deleted_and_written_again_while_it_is_listed_is_there() {
    let fake = five_pages();
    let changes = [Change::Delete("/v2/pages"), Change::Write(LAST, b"again")];
    fake.server().meanwhile.extend(changes);
    assert_eq!(paths(listed(&fake)), pages(&[5]), "the folder went first");
}

#[test]
fn a_round_puts_back_what_was_deleted_while_it_listed() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new();
    let mut remote = connect(&fake);
    let mut laptop = Replica::new(dir.path(), "a");
    for n in 1..=5 {
        laptop.edit(&page(n), "chapter");
    }
    laptop.settle(&mut remote);
    let before = laptop.files();
    let delete = Change::Delete("/v2/pages");
    fake.server().meanwhile.extend([delete]);
    let report = laptop.sync(&mut remote).unwrap();
    assert_eq!(report.uploaded, pages(&[1, 2, 3, 4, 5]), "all restored");
    assert!(laptop.files() == before, "nothing was deleted here");
}

#[test]
fn a_reset_cursor_starts_the_listing_again() {
    let fake = five_pages();
    let delete = Change::Delete(FIRST);
    fake.server().meanwhile.extend([delete]);
    fake.server().resets = 1;
    let found = paths(listed(&fake));
    assert_eq!(found, pages(&[2, 3, 4, 5]), "nothing of the first try");
}

#[test]
fn a_cursor_that_is_always_reset_is_never_a_shorter_listing() {
    let fake = five_pages();
    fake.server().resets = u32::MAX;
    let refused = connect(&fake).list();
    assert!(
        matches!(refused, Err(SyncError::Offline(_))),
        "a later round tries again: {refused:?}"
    );
    assert!(continued(&fake) <= 5, "it gives up soon");
}

#[test]
fn a_folder_deleted_while_it_is_listed_is_an_empty_place() {
    let fake = five_pages();
    let delete = Change::Delete("/v2");
    fake.server().meanwhile.extend([delete]);
    assert_eq!(listed(&fake), []);
}

#[test]
fn a_folder_deleted_after_some_of_it_was_listed_is_never_a_shorter_listing() {
    let fake = five_pages();
    let changes = [Change::Write(FIRST, b"newer"), Change::Delete("/v2")];
    fake.server().meanwhile.extend(changes);
    assert_eq!(listed(&fake), [], "listed again from the start");
}

#[test]
fn a_long_rate_limit_is_kept_without_asking_again() {
    let fake = five_pages();
    let mut remote = connect(&fake);
    remote.list().unwrap();
    fake.server().retry_after = Some(300);
    fake.server().statuses.push_back(429);
    assert!(matches!(remote.list(), Err(SyncError::Offline(_))));
    let asked = fake.server().requests.len();
    let started = Instant::now();
    let early = remote.get(&page(1));
    assert!(matches!(early, Err(SyncError::Offline(_))), "{early:?}");
    assert_eq!(fake.server().requests.len(), asked, "not sent");
    assert!(started.elapsed() < Duration::from_secs(5), "nor waited for");
}

#[test]
fn server_trouble_with_one_file_does_not_hold_up_the_others() {
    let fake = five_pages();
    let mut remote = connect(&fake);
    remote.list().unwrap();
    fake.server().retry_after = Some(300);
    fake.server().statuses.push_back(503);
    let refused = remote.get(&page(1));
    assert!(matches!(refused, Err(SyncError::Offline(_))), "{refused:?}");
    assert_eq!(remote.get(&page(2)).unwrap().0, b"old", "asked at once");
}

#[test]
fn a_short_rate_limit_is_waited_for() {
    let fake = five_pages();
    let mut remote = connect(&fake);
    remote.list().unwrap();
    fake.server().retry_after = Some(1);
    fake.server().statuses.push_back(429);
    assert!(matches!(remote.list(), Err(SyncError::Offline(_))));
    let started = Instant::now();
    assert_eq!(remote.get(&page(1)).unwrap().0, b"old");
    assert!(started.elapsed() > Duration::from_millis(900), "waited");
}
