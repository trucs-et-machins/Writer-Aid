//! Other devices writing at the same moment, and uploads cut off.

use super::tests::{filled, move_to, named, quoted, send, try_send};
use super::{Change, Style, SyncError};

fn theirs(path: &str) -> Change {
    Change::Store(path.to_owned(), b"theirs".to_vec())
}

#[test]
fn a_change_between_check_and_write_is_overwritten() {
    for style in [Style::Nextcloud, Style::Apache] {
        let fake = filled(style);
        fake.server().between.push_back(theirs("d/f"));
        let right = named("d/f", &quoted(&fake.server(), "d/f"));
        assert_eq!(move_to(&fake, "d/f", &[("If", &right)]).status, 204);
        assert_eq!(fake.server().content("d/f").unwrap(), b"new", "{style:?}");
        assert!(fake.server().between.is_empty(), "used up");
    }
}

#[test]
fn a_create_can_land_on_a_file_that_just_came() {
    let fake = filled(Style::Nextcloud);
    fake.server().between.push_back(theirs("d/x"));
    let reply = send(&fake, "PUT", "d/x", &[("If-None-Match", "*")], b"ours");
    assert_eq!(reply.status, 201);
    assert_eq!(fake.server().content("d/x").unwrap(), b"ours");
}

#[test]
fn a_change_right_after_replaces_ours_though_the_reply_says_success() {
    let fake = filled(Style::Nextcloud);
    let ours = quoted(&fake.server(), "d/tmp");
    fake.server().after.push_back(theirs("d/f"));
    let reply = move_to(&fake, "d/f", &[]);
    assert_eq!((reply.status, &reply.headers["etag"]), (204, &ours));
    assert_eq!(fake.server().content("d/f").unwrap(), b"theirs");
}

#[test]
fn a_lying_reply_names_the_tag_of_the_winner() {
    let fake = filled(Style::Nextcloud);
    fake.server().after.push_back(theirs("d/f"));
    fake.server().lying_tag = true;
    let reply = move_to(&fake, "d/f", &[]);
    assert_eq!(reply.headers["etag"], quoted(&fake.server(), "d/f"));
}

#[test]
fn a_refused_or_unconditional_upload_uses_up_no_change() {
    let fake = filled(Style::Apache);
    fake.server().between.push_back(theirs("d/f"));
    send(&fake, "PUT", "d/other", &[], b"x");
    let stale = [("If-Match", "\"no\"")];
    assert_eq!(send(&fake, "PUT", "d/f", &stale, b"x").status, 412);
    assert_eq!(fake.server().between.len(), 1);
}

#[test]
fn a_whole_round_of_others_fits_into_one_change() {
    let fake = filled(Style::Apache);
    let round = vec![theirs("e/one"), Change::Remove("d/f".to_owned())];
    fake.server().after.push_back(Change::All(round));
    assert_eq!(move_to(&fake, "d/x", &[]).status, 201);
    let paths: Vec<String> = fake.server().all().into_keys().collect();
    assert_eq!(paths, ["d/x", "e/one"]);
}

#[test]
fn a_cut_upload_destroys_the_old_file_only_at_nextcloud() {
    for (style, left) in [(Style::Nextcloud, &b""[..]), (Style::Apache, b"old")] {
        let fake = filled(style);
        let cut = try_send(&fake, ("PUT", "d/f"), &[], (b"half", true));
        assert!(matches!(cut, Err(SyncError::Offline(_))), "{cut:?}");
        assert_eq!(fake.server().content("d/f").unwrap(), left, "{style:?}");
    }
}

#[test]
fn a_cut_upload_leaves_no_new_file_and_heeds_conditions() {
    for style in [Style::Nextcloud, Style::Apache] {
        let fake = filled(style);
        let stale = [("If-Match", "\"no\"")];
        try_send(&fake, ("PUT", "d/x"), &[], (b"half", true)).unwrap_err();
        try_send(&fake, ("PUT", "d/f"), &stale, (b"half", true)).unwrap_err();
        assert_eq!(fake.server().content("d/x"), None);
        assert_eq!(fake.server().content("d/f").unwrap(), b"old");
    }
}

#[test]
fn nextcloud_lists_the_old_tag_and_size_of_a_cut_file_until_it_is_read() {
    let fake = filled(Style::Nextcloud);
    let before = fake.server().tag("d/f");
    let sent = vec![b'y'; 9000];
    try_send(&fake, ("PUT", "d/f"), &[], (&sent, true)).unwrap_err();
    assert_eq!(fake.server().tag("d/f"), before);
    let listed = send(&fake, "PROPFIND", "d/f", &[("Depth", "0")], b"");
    let listed = String::from_utf8(listed.body).unwrap();
    assert!(listed.contains("<d:getcontentlength>3<"), "{listed}");
    let read = send(&fake, "GET", "d/f", &[], b"");
    assert_eq!(read.body.len(), 8192, "whole blocks stay");
    assert_ne!(fake.server().tag("d/f"), before);
}

#[test]
fn a_cut_within_the_second_of_the_write_never_shows_in_the_tag() {
    let fake = filled(Style::Nextcloud);
    fake.server().store("d/f", b"fresh");
    let before = fake.server().tag("d/f");
    try_send(&fake, ("PUT", "d/f"), &[], (b"half", true)).unwrap_err();
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").body, b"");
    assert_eq!(fake.server().tag("d/f"), before);
}

#[test]
fn a_file_being_replaced_is_missing_for_a_moment() {
    let fake = filled(Style::Nextcloud);
    fake.server().gap.insert("d/f".to_owned(), 1);
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").status, 404);
    assert_eq!(send(&fake, "GET", "d/f", &[], b"").body, b"old");
}
