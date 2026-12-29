//! Refusals, lost replies, wrong passwords and portals.

use super::tests::{filled, move_to, send, sign_in, try_send};
use super::{ADDRESS, Fake, Http as _, HttpRequest, HttpResponse, PASSWORD, Style, SyncError};

/// A `GET` as the client would send it, at any address, password and cap.
fn fetch(url: &str, password: &str, cap: u64, fake: &Fake) -> Result<HttpResponse, SyncError> {
    let basic = sign_in(password);
    fake.clone().request(&HttpRequest {
        method: "GET",
        url,
        headers: &[("authorization", &basic)],
        body: b"",
        cap,
        cut: false,
    })
}

#[test]
fn ten_wrong_passwords_block_the_right_one_too() {
    let fake = filled(Style::Nextcloud);
    let url = format!("{ADDRESS}/d/f");
    for _ in 0..10 {
        assert_eq!(fetch(&url, "wrong", 999, &fake).unwrap().status, 401);
    }
    assert_eq!(fake.server().wrong_tries, 10);
    assert_eq!(fetch(&url, PASSWORD, 999, &fake).unwrap().status, 429);
}

#[test]
fn a_password_can_be_withdrawn() {
    let fake = filled(Style::Apache);
    "another".clone_into(&mut fake.server().password);
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 401);
}

#[test]
fn only_the_accounts_folder_is_there() {
    let fake = filled(Style::Apache);
    for url in ["https://dav.example/", "https://dav.example/remote.php/dav"] {
        assert_eq!(fetch(url, PASSWORD, 999, &fake).unwrap().status, 404);
    }
    let climb = format!("{ADDRESS}/d/%2E%2E/f");
    assert_eq!(fetch(&climb, PASSWORD, 999, &fake).unwrap().status, 404);
}

#[test]
#[should_panic(expected = "another origin")]
fn another_origin_never_gets_the_password() {
    drop(fetch(
        "https://dav.example.org/",
        PASSWORD,
        99,
        &filled(Style::Apache),
    ));
}

#[test]
#[should_panic(expected = "without sign-in")]
fn every_request_is_signed_in() {
    let request = HttpRequest {
        method: "GET",
        url: ADDRESS,
        headers: &[],
        body: b"",
        cap: 99,
        cut: false,
    };
    drop(filled(Style::Apache).request(&request));
}

#[test]
fn a_reply_over_the_cap_is_an_error() {
    let fake = filled(Style::Apache);
    let url = format!("{ADDRESS}/d/f");
    assert_eq!(fetch(&url, PASSWORD, 3, &fake).unwrap().body, b"old");
    let refused = fetch(&url, PASSWORD, 2, &fake);
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "{refused:?}"
    );
}

#[test]
fn queued_statuses_come_first_and_name_the_wait() {
    let fake = filled(Style::Nextcloud);
    fake.server().statuses.extend([503, 500]);
    fake.server().retry_after = Some(7);
    let busy = send(&fake, "GET", "d/f", &[], b"");
    assert_eq!(
        (busy.status, busy.headers["retry-after"].as_str()),
        (503, "7")
    );
    let broken = send(&fake, "GET", "d/f", &[], b"");
    assert_eq!(
        (broken.status, broken.headers.get("retry-after")),
        (500, None)
    );
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 200);
}

#[test]
fn one_path_can_be_refused_also_as_a_destination() {
    let fake = filled(Style::Apache);
    fake.server().refuse.insert("d/f".to_owned(), 507);
    assert_eq!(move_to(&fake, "d/f", &[]).status, 507);
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 200, "full");
    fake.server().refuse.insert("d/f".to_owned(), 403);
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 403);
    assert_eq!(send(&fake, "GET", "d/tmp", &[], b"").status, 200);
}

#[test]
fn an_upload_can_be_too_long() {
    let fake = filled(Style::Apache);
    fake.server().limit = Some((3, 413));
    assert_eq!(send(&fake, "PUT", "d/x", &[], b"1234").status, 413);
    assert_eq!(send(&fake, "PUT", "d/x", &[], b"123").status, 201);
}

#[test]
fn nextcloud_locks_a_file_in_use_but_lists_it() {
    let fake = filled(Style::Nextcloud);
    fake.server().busy.insert("d/f".to_owned());
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 423);
    assert_eq!(move_to(&fake, "d/f", &[]).status, 423);
    assert_eq!(send(&fake, "PROPFIND", "d/f", &[], b"").status, 207);
}

#[test]
fn a_lost_reply_leaves_the_write_done() {
    let fake = filled(Style::Apache);
    fake.server().lost_reply = true;
    let stale = [("If-Match", "\"no\"")];
    assert_eq!(send(&fake, "PUT", "d/f", &stale, b"x").status, 412);
    let lost = try_send(&fake, ("PUT", "d/f"), &[], (b"x", false));
    assert!(matches!(lost, Err(SyncError::Offline(_))), "{lost:?}");
    assert_eq!(fake.server().content("d/f").unwrap(), b"x");
    assert_eq!(send(&fake, "PUT", "d/f", &[], b"y").status, 204);
}

#[test]
fn the_reply_to_one_method_can_be_lost() {
    let fake = filled(Style::Apache);
    fake.server().lost_on = Some("DELETE");
    assert_eq!(send(&fake, "PUT", "d/f", &[], b"y").status, 204);
    try_send(&fake, ("DELETE", "d/f"), &[], (b"", false)).unwrap_err();
    assert_eq!(fake.server().content("d/f"), None);
}

#[test]
fn a_portal_answers_everything_with_its_page() {
    let fake = filled(Style::Apache);
    fake.server().page = Some((200, "<html>sign in</html>"));
    let reply = send(&fake, "PUT", "d/x", &[], b"x");
    assert_eq!(
        (reply.status, reply.body.as_slice()),
        (200, &b"<html>sign in</html>"[..])
    );
    assert_eq!(fake.server().content("d/x"), None);
}

#[test]
fn everything_can_be_sent_elsewhere() {
    let fake = filled(Style::Apache);
    fake.server().redirect = Some("https://login.example/".to_owned());
    let reply = send(&fake, "GET", "d/f", &[], b"");
    assert_eq!(reply.status, 302);
    assert_eq!(reply.headers["location"], "https://login.example/");
}

#[test]
fn requests_are_logged_decoded_and_the_debug_form_says_nothing() {
    let mut fake = filled(Style::Apache);
    send(&fake, "GET", "Writer%20Aid/v2", &[], b"");
    let expected = ("GET".to_owned(), "Writer Aid/v2".to_owned());
    assert_eq!(fake.server().requests, [expected]);
    assert_eq!(format!("{fake:?}"), "Fake { .. }");
    assert_eq!(fake.post(ADDRESS, &[], b"").unwrap().status, 405);
}
