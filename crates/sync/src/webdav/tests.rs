//! The WebDAV remote against the fake server.

mod connect;
mod listing;
mod races;
mod review;
mod trouble;

use std::time::Duration;

use super::fake::{ADDRESS, Fake, PASSWORD, Style, USER};
use super::{Account, Address, WebDavRemote, Writing};
use crate::Versioned;
use crate::testkit::contract;

fn account() -> Account {
    let address = Address::webdav(ADDRESS).unwrap();
    Account::new(address, USER, PASSWORD).unwrap()
}

/// The place at `fake`, written to as its style allows; no wait between two looks.
fn place(fake: &Fake, style: Style) -> WebDavRemote<Fake> {
    let writing = match style {
        Style::NoIf => Writing::Direct,
        Style::Nextcloud | Style::Apache | Style::Blind | Style::IgnoresCreate | Style::NoTags => {
            Writing::Aside
        },
    };
    device(fake, writing, "device1")
}

fn device(fake: &Fake, writing: Writing, name: &str) -> WebDavRemote<Fake> {
    let mut at = WebDavRemote::new(fake.clone(), account(), writing, name);
    at.pause = Duration::ZERO;
    at
}

/// A server of `style` whose folder "Writer Aid" exists, as after connecting.
fn connected(style: Style) -> Fake {
    let fake = Fake::new(style);
    let made = super::write::make_folder(&mut place(&fake, style), "");
    made.unwrap();
    fake.server().requests.clear();
    fake
}

#[test]
fn every_kind_of_server_that_is_accepted_keeps_the_contract() {
    for style in [Style::Nextcloud, Style::Apache, Style::NoIf] {
        let fake = connected(style);
        contract(&mut Versioned::new(place(&fake, style)));
        let left = fake.server().all();
        let aside = left.keys().filter(|path| path.contains("/tmp/"));
        assert_eq!(aside.count(), 0, "{style:?} leaves nothing aside");
    }
}

#[test]
fn debug_names_neither_server_nor_user() {
    let shown = format!("{:?}", place(&connected(Style::Apache), Style::Apache));
    assert!(
        !shown.contains(USER) && !shown.contains("dav.example"),
        "{shown}"
    );
}
