//! The connect test: which services are accepted, and what a writer is told otherwise.

use super::{connected, device, place};
use crate::SyncError;
use crate::webdav::Writing;
use crate::webdav::check::tested;
use crate::webdav::fake::{Fake, Style};

fn outcome(fake: &Fake) -> Result<Writing, SyncError> {
    tested(&mut device(fake, Writing::Aside, "device1"))
}

#[test]
fn a_service_is_accepted_only_if_it_never_overwrites_blindly() {
    let expected = [
        (Style::Nextcloud, Some(Writing::Aside)),
        (Style::Apache, Some(Writing::Aside)),
        (Style::NoIf, Some(Writing::Direct)),
        (Style::Blind, None),
        (Style::IgnoresCreate, None),
        (Style::NoTags, None),
    ];
    for (style, writing) in expected {
        let fake = Fake::new(style);
        match (outcome(&fake), writing) {
            (Ok(found), Some(writing)) => assert_eq!(found, writing, "{style:?}"),
            (Err(SyncError::Unsafe), None) => {},
            (other, _) => panic!("{style:?}: {other:?}"),
        }
        assert!(
            fake.server().all().is_empty(),
            "{style:?}: test files removed"
        );
        assert!(fake.server().folders.contains("Writer Aid"), "{style:?}");
    }
}

#[test]
fn files_written_straight_need_a_server_that_survives_a_cut() {
    let fake = connected(Style::Nextcloud);
    super::super::write::make_folder(&mut place(&fake, Style::Nextcloud), "tmp").unwrap();
    let mut at = device(&fake, Writing::Direct, "device1");
    let passed = super::super::check::trial(&mut at, "tmp/x").unwrap();
    assert!(!passed, "a cut upload destroys the old file there");
}

#[test]
fn a_wrong_password_is_tried_once() {
    let fake = Fake::new(Style::Nextcloud);
    "another".clone_into(&mut fake.server().password);
    let mut at = device(&fake, Writing::Aside, "device1");
    assert!(matches!(tested(&mut at), Err(SyncError::Auth)));
    assert!(matches!(tested(&mut at), Err(SyncError::Auth)));
    assert_eq!(fake.server().wrong_tries, 1, "nothing is sent again");
}

#[test]
fn an_address_without_files_says_so() {
    let page = Fake::new(Style::Apache);
    page.server().page = Some((200, "<html>Sign in to the hotel Wi-Fi</html>"));
    let moved = Fake::new(Style::Apache);
    moved.server().redirect = Some("https://evil.example/".to_owned());
    let gone = Fake::new(Style::Apache);
    gone.server().statuses.push_back(404);
    for fake in [page, moved, gone] {
        let found = outcome(&fake);
        assert!(matches!(found, Err(SyncError::Address(_))), "{found:?}");
    }
}

#[test]
fn a_full_or_silent_service_is_not_called_unsafe() {
    let full = Fake::new(Style::Nextcloud);
    full.server().limit = Some((0, 507));
    let found = outcome(&full);
    assert!(matches!(found, Err(SyncError::Full(_))), "{found:?}");
    let silent = Fake::new(Style::Nextcloud);
    silent.server().statuses.extend([207, 201, 201, 503]);
    let unheard = outcome(&silent);
    assert!(
        !matches!(unheard, Err(SyncError::Unsafe) | Ok(_)),
        "{unheard:?}"
    );
}
