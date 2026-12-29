//! What Nextcloud and Apache really answer (2026-12-29), and replies that must be refused.

use super::{Found, entries, tag};

/// Nextcloud 35: another prefix for its own names, a 404 `propstat` for what a folder lacks.
const NEXTCLOUD: &str = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:" xmlns:s="http://sabredav.org/ns" xmlns:oc="http://owncloud.org/ns"><d:response><d:href>/remote.php/webdav/wa/</d:href><d:propstat><d:prop><d:getetag>&quot;6b331ae20b4ce&quot;</d:getetag><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:getcontentlength/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response><d:response><d:href>/remote.php/webdav/wa/a.wa</d:href><d:propstat><d:prop><d:getetag>&quot;e945&quot;</d:getetag><d:getcontentlength>3</d:getcontentlength><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;

/// Apache 2.4: the namespace again under several prefixes, text between elements.
const APACHE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:" xmlns:ns0="DAV:">
<D:response xmlns:lp1="DAV:" xmlns:lp2="http://apache.org/dav/props/" xmlns:g0="DAV:">
<D:href>/wa/</D:href>
<D:propstat>
<D:prop>
<lp1:getetag>"1000-663bc99d2fa5e"</lp1:getetag>
<lp1:resourcetype><D:collection/></lp1:resourcetype>
</D:prop>
<D:status>HTTP/1.1 200 OK</D:status>
</D:propstat>
</D:response>
</D:multistatus>
"#;

fn found(href: &str, tag: &str, size: Option<u64>, folder: bool) -> Found {
    Found {
        href: href.to_owned(),
        tag: Some(tag.to_owned()),
        size,
        folder,
        refused: false,
    }
}

/// One entry of a listing with the properties `props` and the status `status`.
fn one(props: &str, status: &str) -> String {
    format!(
        r#"<multistatus xmlns="DAV:"><response><href>/a</href><propstat><prop>{props}</prop><status>HTTP/1.1 {status}</status></propstat></response></multistatus>"#
    )
}

#[test]
fn reads_both_servers() {
    let nextcloud = entries(NEXTCLOUD.as_bytes()).unwrap();
    let folder = found("/remote.php/webdav/wa/", "6b331ae20b4ce", None, true);
    let file = found("/remote.php/webdav/wa/a.wa", "e945", Some(3), false);
    assert_eq!(nextcloud, [folder, file]);
    let apache = entries(APACHE.as_bytes()).unwrap();
    assert_eq!(apache, [found("/wa/", "1000-663bc99d2fa5e", None, true)]);
}

#[test]
fn a_listing_cut_anywhere_is_refused() {
    for whole in [NEXTCLOUD, APACHE.trim_end()] {
        for end in 0..whole.len() {
            let cut = entries(&whole.as_bytes()[..end]);
            assert!(cut.is_err(), "cut at {end}: {cut:?}");
        }
    }
}

#[test]
fn hostile_or_foreign_replies_are_refused() {
    let bomb = r#"<!DOCTYPE x [<!ENTITY a "aaaa">]><multistatus xmlns="DAV:"/>"#;
    let entity = one("<getetag>&a;</getetag>", "200 OK");
    let page = "<html><body>Sign in to the hotel Wi-Fi</body></html>";
    let foreign = r#"<multistatus xmlns="https://example.org/"/>"#;
    let twice = r#"<multistatus xmlns="DAV:"/><multistatus xmlns="DAV:"/>"#;
    let deep = one(&["<x>".repeat(40), "</x>".repeat(40)].concat(), "200 OK");
    let status = one("", "fine");
    let texts = [
        bomb, &entity, page, foreign, twice, &deep, &status, "", "{}",
    ];
    for text in texts {
        assert!(entries(text.as_bytes()).is_err(), "{text}");
    }
    assert!(entries(&[0xFF, 0xFE, 0x3C]).is_err(), "not UTF-8");
}

#[test]
fn properties_of_a_refused_propstat_do_not_count() {
    let refused = one("<getetag>\"x\"</getetag>", "403 Forbidden");
    assert_eq!(entries(refused.as_bytes()).unwrap()[0].tag, None);
    let entry = r#"<multistatus xmlns="DAV:"><response><href>/a</href><status>HTTP/1.1 423 Locked</status></response></multistatus>"#;
    assert!(entries(entry.as_bytes()).unwrap()[0].refused);
}

#[test]
fn only_the_address_of_the_entry_itself_is_taken() {
    let owner = one("<owner><href>/someone</href></owner>", "200 OK");
    assert_eq!(entries(owner.as_bytes()).unwrap()[0].href, "/a");
}

#[test]
fn tags_have_one_form() {
    for same in ["\"3-66\"", "W/\"3-66\"", " \"3-66\" ", "3-66"] {
        assert_eq!(tag(same).as_deref(), Some("3-66"), "{same}");
    }
    for none in ["", "\"\"", "a\r\nX: y", "a\" b"] {
        assert_eq!(tag(none), None, "{none}");
    }
}
