//! `PROPFIND` and the names in it.

use super::tests::{EVERY, filled, send};
use super::{Fake, HttpResponse, Style};

const ASK: &[u8] = b"<?xml version=\"1.0\"?><d:propfind xmlns:d=\"DAV:\"><d:prop>\
    <d:getetag/><d:getcontentlength/><d:resourcetype/><d:nosuch/></d:prop></d:propfind>";

fn list(fake: &Fake, path: &str, depth: &str) -> HttpResponse {
    send(fake, "PROPFIND", path, &[("Depth", depth)], ASK)
}

fn text(reply: &HttpResponse) -> String {
    String::from_utf8(reply.body.clone()).unwrap()
}

fn hrefs(reply: &HttpResponse) -> Vec<String> {
    let text = text(reply);
    let pieces = text.split("href>").skip(1).step_by(2);
    pieces
        .map(|piece| piece.trim_end_matches("</d:").trim_end_matches("</D:"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn nextcloud_lists_in_its_own_xml() {
    let fake = Fake::new(Style::Nextcloud);
    fake.server().store("d/f", b"old");
    let tag = fake.server().tag("d/f").unwrap();
    let expected = format!(
        "<d:response><d:href>/remote.php/webdav/d/f</d:href><d:propstat><d:prop>\
         <d:getetag>&quot;{tag}&quot;</d:getetag><d:getcontentlength>3</d:getcontentlength>\
         <d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>\
         <d:propstat><d:prop><d:nosuch/></d:prop><d:status>HTTP/1.1 404 Not Found</d:status>\
         </d:propstat></d:response></d:multistatus>\n"
    );
    let reply = list(&fake, "d", "1");
    assert_eq!(reply.status, 207);
    assert!(text(&reply).ends_with(&expected), "{}", text(&reply));
}

#[test]
fn apache_lists_in_its_own_xml() {
    let fake = Fake::new(Style::Apache);
    fake.server().store("d/f", b"old");
    let tag = fake.server().tag("d/f").unwrap();
    let expected = format!(
        "<D:href>/remote.php/webdav/d/f</D:href>\n<D:propstat>\n<D:prop>\n\
         <lp1:getetag>\"{tag}\"</lp1:getetag>\n<lp1:getcontentlength>3</lp1:getcontentlength>\n\
         <lp1:resourcetype/>\n</D:prop>\n<D:status>HTTP/1.1 200 OK</D:status>\n</D:propstat>\n\
         <D:propstat>\n<D:prop>\n<g0:nosuch/>\n</D:prop>\n\
         <D:status>HTTP/1.1 404 Not Found</D:status>\n</D:propstat>\n</D:response>\n\
         </D:multistatus>\n"
    );
    let listed = text(&list(&fake, "d/", "1"));
    assert!(listed.ends_with(&expected), "{listed}");
}

#[test]
fn the_folder_itself_comes_first_and_depth_is_kept() {
    for style in EVERY {
        let fake = filled(style);
        fake.server().store("d/sub/deep", b"");
        let mut listed = hrefs(&list(&fake, "d/", "1"));
        assert_eq!(listed.remove(0), "/remote.php/webdav/d/", "{style:?}");
        listed.sort();
        let names = ["d/f", "d/sub/", "d/tmp"].map(|name| format!("/remote.php/webdav/{name}"));
        assert_eq!(listed, names, "{style:?}");
        assert_eq!(hrefs(&list(&fake, "", "0")), ["/remote.php/webdav/"]);
        assert_eq!(list(&fake, "none/", "1").status, 404);
    }
}

#[test]
fn only_nextcloud_lists_everything_at_once() {
    let reply = list(&filled(Style::Nextcloud), "", "infinity");
    assert_eq!(hrefs(&reply).len(), 4);
    assert_eq!(list(&filled(Style::Apache), "", "infinity").status, 403);
}

#[test]
fn apache_redirects_a_folder_named_without_its_slash() {
    let reply = list(&filled(Style::Apache), "d", "1");
    let to = "https://dav.example/remote.php/webdav/d/";
    assert_eq!(
        (reply.status, reply.headers["location"].as_str()),
        (301, to)
    );
}

#[test]
fn names_are_encoded_as_measured() {
    let name = "d/a b&\u{E9}+(1)['~";
    for (style, shown) in [
        (Style::Nextcloud, "d/a%20b%26%c3%a9%2b(1)%5b%27~"),
        (Style::Apache, "d/a%20b&amp;%c3%a9+(1)%5b'~"),
    ] {
        let fake = Fake::new(style);
        fake.server().folders.insert("d".to_owned());
        let sent = "d/a%20b%26%C3%A9%2B(1)%5B%27~";
        assert_eq!(send(&fake, "PUT", sent, &[], b"x").status, 201);
        assert!(fake.server().content(name).is_some(), "{style:?}");
        let listed = hrefs(&list(&fake, "d/", "1"));
        assert_eq!(listed[1], format!("/remote.php/webdav/{shown}"));
    }
}

#[test]
fn without_tags_a_file_is_listed_without_getetag() {
    let fake = filled(Style::NoTags);
    let listed = text(&list(&fake, "d/f", "0"));
    assert!(listed.contains("<g0:getetag/>"), "{listed}");
    let reply = send(&fake, "GET", "d/f", &[], b"");
    assert!(!reply.headers.contains_key("etag"), "none in a download");
}

#[test]
fn a_question_for_everything_names_no_missing_property() {
    let fake = filled(Style::Nextcloud);
    let listed = text(&send(&fake, "PROPFIND", "d", &[], b""));
    assert!(listed.contains("<d:getlastmodified>Fri, 15 Jan 2027 08:00:00 GMT<"));
    assert!(!listed.contains("404"), "{listed}");
}

#[test]
fn a_broken_question_is_refused() {
    let fake = filled(Style::Apache);
    let reply = send(&fake, "PROPFIND", "d/", &[("Depth", "1")], b"<bad");
    assert_eq!(reply.status, 400);
}

#[test]
fn a_raw_listing_is_sent_once() {
    let fake = filled(Style::Nextcloud);
    fake.server().raw_listing = Some(b"<cut".to_vec());
    let reply = list(&fake, "d", "1");
    assert_eq!((reply.status, reply.body.as_slice()), (207, &b"<cut"[..]));
    assert_eq!(hrefs(&list(&fake, "d", "1")).len(), 3);
}
