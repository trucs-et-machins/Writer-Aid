//! The fake answers as the real servers were measured to.

use super::{
    ADDRESS, Fake, Http as _, HttpRequest, HttpResponse, PASSWORD, Server, Style, SyncError, USER,
    paths,
};

pub(super) const EVERY: [Style; 6] = [
    Style::Nextcloud,
    Style::Apache,
    Style::NoIf,
    Style::Blind,
    Style::IgnoresCreate,
    Style::NoTags,
];

/// A server that holds `d/f` with `old`, written long ago, and `d/tmp` with `new`.
pub(super) fn filled(style: Style) -> Fake {
    let fake = Fake::new(style);
    {
        let mut server = fake.server();
        server.store("d/f", b"old");
        server.store("d/tmp", b"new");
        server.now += 5000;
    }
    fake
}

pub(super) fn sign_in(password: &str) -> String {
    let pair = paths::base64(format!("{USER}:{password}").as_bytes());
    format!("Basic {pair}")
}

pub(super) fn try_send(
    fake: &Fake,
    line: (&str, &str),
    headers: &[(&str, &str)],
    body: (&[u8], bool),
) -> Result<HttpResponse, SyncError> {
    let basic = sign_in(PASSWORD);
    let mut all = vec![("Authorization", basic.as_str())];
    all.extend_from_slice(headers);
    let url = format!("{ADDRESS}/{}", line.1);
    fake.clone().request(&HttpRequest {
        method: line.0,
        url: &url,
        headers: &all,
        body: body.0,
        cap: 1 << 20,
        cut: body.1,
    })
}

pub(super) fn send(
    fake: &Fake,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> HttpResponse {
    try_send(fake, (method, path), headers, (body, false)).unwrap()
}

pub(super) fn quoted(server: &Server, path: &str) -> String {
    format!("\"{}\"", server.tag(path).unwrap())
}

/// `MOVE`s `d/tmp` onto `to` with these headers.
pub(super) fn move_to(fake: &Fake, to: &str, headers: &[(&str, &str)]) -> HttpResponse {
    let url = format!("{ADDRESS}/{to}");
    let mut all = vec![("Destination", url.as_str())];
    all.extend_from_slice(headers);
    send(fake, "MOVE", "d/tmp", &all, b"")
}

pub(super) fn named(path: &str, tag: &str) -> String {
    format!("<{ADDRESS}/{path}> ([{tag}])")
}

#[test]
fn a_second_create_is_refused_unless_the_service_ignores_that() {
    for style in EVERY {
        let fake = filled(style);
        let put = send(&fake, "PUT", "d/f", &[("If-None-Match", "*")], b"x").status;
        let moved = move_to(&fake, "d/f", &[("Overwrite", "F")]).status;
        let blind = [Style::Blind, Style::IgnoresCreate].contains(&style);
        let expected = if blind { (204, 204) } else { (412, 412) };
        assert_eq!((put, moved), expected, "{style:?}");
    }
}

#[test]
fn if_match_compares_tags() {
    for style in EVERY {
        let fake = filled(style);
        let stale = send(&fake, "PUT", "d/f", &[("If-Match", "\"no\"")], b"x").status;
        let tag = quoted(&fake.server(), "d/f");
        let right = send(&fake, "PUT", "d/f", &[("If-Match", &tag)], b"x").status;
        let expected = match style {
            Style::Blind => (204, 204),
            Style::NoTags => (412, 412),
            Style::Nextcloud | Style::Apache | Style::NoIf | Style::IgnoresCreate => (412, 204),
        };
        assert_eq!((stale, right), expected, "{style:?}");
    }
}

#[test]
fn if_guards_the_destination_of_a_move() {
    for style in EVERY {
        let fake = filled(style);
        let stale = move_to(&fake, "d/f", &[("If", &named("d/f", "\"no\""))]).status;
        fake.server().store("d/tmp", b"new");
        let right = named("d/f", &quoted(&fake.server(), "d/f"));
        let right = move_to(&fake, "d/f", &[("If", &right)]).status;
        let expected = match style {
            Style::Blind => (204, 204),
            Style::NoTags | Style::NoIf => (412, 412),
            Style::Nextcloud | Style::Apache | Style::IgnoresCreate => (412, 204),
        };
        assert_eq!((stale, right), expected, "{style:?}");
    }
}

#[test]
fn an_if_naming_a_missing_file_is_404_at_nextcloud_and_412_at_apache() {
    for (style, status) in [(Style::Nextcloud, 404), (Style::Apache, 412)] {
        let refused = move_to(&filled(style), "d/x", &[("If", &named("d/x", "\"no\""))]);
        assert_eq!(refused.status, status, "{style:?}");
    }
}

#[test]
fn an_if_the_server_makes_nothing_of_does_not_protect() {
    let sloppy = [("If", "garbage")];
    assert_eq!(
        move_to(&filled(Style::Nextcloud), "d/f", &sloppy).status,
        204
    );
    assert_eq!(move_to(&filled(Style::Apache), "d/f", &sloppy).status, 400);
    let other = named("d/other", "\"no\"");
    let fake = filled(Style::Apache);
    assert_eq!(move_to(&fake, "d/f", &[("If", &other)]).status, 204);
}

#[test]
fn apache_shows_a_weak_tag_for_a_second_and_does_not_take_it_back_in_if_match() {
    let fake = filled(Style::Apache);
    let reply = send(&fake, "PUT", "d/f", &[], b"x");
    assert!(!reply.headers.contains_key("etag"), "none after an upload");
    let strong = quoted(&fake.server(), "d/f");
    let weak = send(&fake, "GET", "d/f", &[], b"").headers["etag"].clone();
    assert_eq!(weak, format!("W/{strong}"));
    let refused = send(&fake, "PUT", "d/f", &[("If-Match", &weak)], b"y");
    assert_eq!(refused.status, 412);
    let taken = move_to(&fake, "d/f", &[("If", &named("d/f", &weak))]);
    assert_eq!(taken.status, 204, "but `If` takes it");
    fake.server().now += 9000;
    let settled = send(&fake, "GET", "d/f", &[], b"").headers["etag"].clone();
    assert_eq!(settled, quoted(&fake.server(), "d/f"));
}

#[test]
fn nextcloud_takes_no_weak_tag_and_tells_the_current_one_when_it_refuses() {
    let fake = filled(Style::Nextcloud);
    let strong = quoted(&fake.server(), "d/f");
    let weak = format!("W/{strong}");
    let moved = move_to(&fake, "d/f", &[("If", &named("d/f", &weak))]);
    assert_eq!(moved.status, 412);
    let refused = send(&fake, "PUT", "d/f", &[("If-Match", &weak)], b"y");
    assert_eq!((refused.status, &refused.headers["etag"]), (412, &strong));
}

#[test]
fn a_tag_is_new_on_every_write_and_moves_with_the_file() {
    for style in [Style::Nextcloud, Style::Apache] {
        let fake = filled(style);
        let before = fake.server().tag("d/f");
        fake.server().store("d/f", b"old");
        assert_ne!(fake.server().tag("d/f"), before, "{style:?}: same bytes");
        let moving = fake.server().tag("d/tmp");
        move_to(&fake, "d/f", &[]);
        assert_eq!(fake.server().tag("d/f"), moving, "{style:?}");
        assert_eq!(fake.server().content("d/tmp"), None);
        assert_eq!(fake.server().all().len(), 1);
    }
}

#[test]
fn folders_and_missing_ones_answer_as_measured() {
    for (style, again, upload, moved) in [
        (Style::Nextcloud, 405, 409, 409),
        (Style::Apache, 301, 403, 500),
    ] {
        let fake = filled(style);
        assert_eq!(send(&fake, "MKCOL", "e/", &[], b"").status, 201);
        assert!(fake.server().folders.contains("e"));
        assert_eq!(send(&fake, "MKCOL", "e/", &[], b"").status, 405);
        assert_eq!(send(&fake, "MKCOL", "e", &[], b"").status, again);
        assert_eq!(send(&fake, "MKCOL", "no/e", &[], b"").status, 409);
        assert_eq!(send(&fake, "PUT", "no/f", &[], b"").status, upload);
        fake.server().missing_parent = 404;
        assert_eq!(send(&fake, "PUT", "no/f", &[], b"").status, 404);
        assert_eq!(move_to(&fake, "no/f", &[]).status, moved);
    }
}

#[test]
fn delete_honours_its_condition_and_takes_a_folder_whole() {
    for (style, gone) in [(Style::Nextcloud, 412), (Style::Apache, 404)] {
        let fake = filled(style);
        let stale = [("If-Match", "\"no\"")];
        assert_eq!(send(&fake, "DELETE", "d/f", &stale, b"").status, 412);
        assert_eq!(send(&fake, "DELETE", "d/f", &[], b"").status, 204);
        assert_eq!(send(&fake, "DELETE", "d/f", &stale, b"").status, gone);
        assert_eq!(send(&fake, "DELETE", "d/", &[], b"").status, 204);
        assert!(fake.server().all().is_empty(), "{style:?}");
    }
}

#[test]
fn a_move_checks_its_destination_as_measured() {
    for (style, onto, under) in [(Style::Nextcloud, 204, 415), (Style::Apache, 301, 400)] {
        let fake = filled(style);
        fake.server().folders.insert("e".to_owned());
        assert_eq!(move_to(&fake, "d/f/x", &[]).status, under, "{style:?}");
        assert_eq!(move_to(&fake, "d/tmp", &[]).status, 403, "{style:?}");
        assert_eq!(move_to(&fake, "e", &[]).status, onto, "{style:?}");
    }
}

#[test]
fn a_wiped_place_answers_404() {
    let fake = filled(Style::Nextcloud);
    fake.server().remove("d");
    assert_eq!(send(&fake, "PROPFIND", "", &[], b"").status, 207);
    fake.server().remove("");
    assert_eq!(send(&fake, "PROPFIND", "", &[], b"").status, 404);
}
