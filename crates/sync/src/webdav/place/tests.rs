//! Addresses as writers type them.

use super::{Address, ours};
use crate::SyncError;
use crate::webdav::Account;

fn webdav(typed: &str) -> String {
    Address::webdav(typed).unwrap().as_text()
}

fn nextcloud(typed: &str) -> String {
    Address::nextcloud(typed).unwrap().as_text()
}

#[test]
fn addresses_are_read_as_typed() {
    assert_eq!(
        webdav(" Files.Example.org/dav/ "),
        "https://files.example.org/dav"
    );
    assert_eq!(webdav("HTTPS://x.org:8443"), "https://x.org:8443");
    assert_eq!(
        webdav("https://x.org/Mes écrits/a%20b"),
        "https://x.org/Mes%20%C3%A9crits/a%20b"
    );
    assert_eq!(webdav("https://[fd00::1]:444/d"), "https://[fd00::1]:444/d");
    let again = webdav("https://x.org/a%2Bb+c");
    assert_eq!(webdav(&again), again, "reads its own text");
}

#[test]
fn unsafe_addresses_are_refused_without_repeating_them() {
    let bad = [
        "http://canary.org",
        "ftp://canary.org",
        "https://canary:pw@x.org",
        "canary@x.org/dav",
        "",
        "https://",
        "https:///canary",
        "https://canary.org:0",
        "https://canary.org:99999",
        "https://canary org/",
        "https://x.org/canary?x=1",
        "https://x.org/canary#x",
        "https://x.org/canary/../b",
        "https://x.org/canary/%2e%2e/b",
        "https://x.org/canary%2Fb",
        "https://x.org/canary\r\nX: y",
        "https://x.org\\canary",
        "https://cañary.org",
    ];
    for typed in bad {
        let err = Address::webdav(typed).unwrap_err();
        assert!(matches!(err, SyncError::Address(_)), "{typed}: {err:?}");
        assert!(!format!("{err} {err:?}").contains("canary"), "{err}");
    }
}

#[test]
fn any_page_of_a_nextcloud_names_its_server() {
    for page in [
        "",
        "/",
        "/index.php/apps/files/?dir=/x",
        "/apps/dashboard/",
        "/login",
        "/remote.php/dav/files/ana/",
        "/settings/user/security#x",
    ] {
        assert_eq!(
            nextcloud(&format!("cloud.x.org{page}")),
            "https://cloud.x.org",
            "{page}"
        );
        assert_eq!(
            nextcloud(&format!("https://x.org/nc{page}")),
            "https://x.org/nc",
            "{page}"
        );
    }
    assert_eq!(
        nextcloud("x.org/appstore"),
        "https://x.org/appstore",
        "only whole names"
    );
    let files = Address::nextcloud("x.org").unwrap().nextcloud_files();
    assert_eq!(files.as_text(), "https://x.org/remote.php/webdav");
}

#[test]
fn urls_are_encoded_and_answers_are_matched() {
    let at = Address::webdav("https://x.org/dav/a b").unwrap();
    assert_eq!(
        at.url(&ours("v2/x (1).wa")),
        "https://x.org/dav/a%20b/Writer%20Aid/v2/x%20%281%29.wa"
    );
    assert_eq!(
        at.url(&ours("v2/")),
        "https://x.org/dav/a%20b/Writer%20Aid/v2/"
    );
    assert_eq!(at.url(""), "https://x.org/dav/a%20b/");
    let below = |href: &str| at.below(href);
    assert_eq!(
        below("/dav/a%20b/Writer%20Aid/v2/").as_deref(),
        Some("Writer Aid/v2")
    );
    assert_eq!(
        below("http://other/dav/a b/c").as_deref(),
        Some("c"),
        "any server name"
    );
    assert_eq!(below("/dav/a%20b").as_deref(), Some(""));
    for outside in [
        "/dav/a%20bc/x",
        "/other",
        "",
        "https://x.org",
        "/dav/a%20b/%ff",
    ] {
        assert_eq!(below(outside), None, "{outside}");
    }
}

#[test]
fn accounts_hide_who_signs_in() {
    let at = || Address::webdav("https://canary.org").unwrap();
    let account = Account::new(at(), " canary ", "canary pw\n").unwrap();
    assert_eq!(
        (account.user(), account.password()),
        ("canary", "canary pw")
    );
    assert_eq!(account.basic().expose(), "Basic Y2FuYXJ5OmNhbmFyeSBwdw==");
    let shown = format!("{account:?} {:?} {:?}", account.address(), account.basic());
    assert!(
        !shown.contains("canary") && !shown.contains("Y2Fu"),
        "{shown}"
    );
    for (user, password) in [
        ("", "x"),
        ("x", " "),
        ("a:b", "x"),
        ("a\nb", "x"),
        ("a", "x\ny"),
    ] {
        assert!(
            Account::new(at(), user, password).is_err(),
            "{user:?} {password:?}"
        );
    }
}
