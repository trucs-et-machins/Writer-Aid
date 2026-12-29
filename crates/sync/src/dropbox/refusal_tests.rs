//! How a refusal from Dropbox is reported.

use super::fake::{APP_KEY, Fake};
use super::{DropboxRemote, RefreshToken};
use crate::{Remote as _, RemoteEntry, Versioned};

#[test]
fn a_plain_text_refusal_is_kept_short_and_harmless() {
    let body = "Error in call to API function \"files/download\": <b>bad</b>\n".repeat(9);
    let said = super::api::said(body.as_bytes());
    assert!(
        said.starts_with("Error in call to API function \"files/download\": "),
        "{said}"
    );
    assert!(!said.contains(['<', '\n']), "{said}");
    assert_eq!(said.chars().count(), 160, "kept short");
}

const OTHER_HEADER: &str = "/v4/vault.json";

/// Whether a place holding `stored` notices another format when Dropbox answers the
/// metadata of `v4/vault.json` with the error `refusal` (none: it is simply looked at).
fn other_format_noticed(stored: &str, refusal: Option<&str>) -> bool {
    let fake = Fake::new();
    fake.server().store(stored, b"x", "r0");
    if let Some(summary) = refusal {
        fake.server()
            .refusals
            .insert(OTHER_HEADER.to_owned(), summary.to_owned());
    }
    let refresh = RefreshToken::new("refresh-0".to_owned());
    let mut dropbox = DropboxRemote::new(fake.clone(), APP_KEY, refresh);
    let listed = dropbox.list().unwrap();
    assert_eq!(
        fake.server().probes,
        [OTHER_HEADER],
        "the header was looked for"
    );
    let header = RemoteEntry::unreadable("v4/vault.json".to_owned());
    assert_eq!(
        listed.contains(&header),
        !listed.is_empty(),
        "only ever unreadable"
    );
    let mut ours = Versioned::new(&mut dropbox);
    assert_eq!(ours.list().unwrap(), [], "nothing of ours");
    ours.others()
}

#[test]
fn a_header_dropbox_will_not_describe_counts_as_there_never_as_absent() {
    for summary in [
        "path/restricted_content/..",
        "path/malformed_path/..",
        "path/unsupported_content_type/",
        "other/..",
        "",
    ] {
        assert!(
            other_format_noticed(OTHER_HEADER, Some(summary)),
            "{summary:?}: may hide a newer format"
        );
    }
}

#[test]
fn only_a_genuine_not_found_means_no_other_format() {
    let not_found = Some("path/not_found/..");
    assert!(!other_format_noticed("/v4/pages/x.wa", None), "no header");
    let inside = format!("{OTHER_HEADER}/x.wa");
    assert!(
        !other_format_noticed(&inside, None),
        "a folder of that name"
    );
    assert!(
        !other_format_noticed(OTHER_HEADER, not_found),
        "said absent"
    );
    assert!(other_format_noticed(OTHER_HEADER, None), "a header");
}

#[test]
fn an_unknown_refusal_is_named_by_its_tags_and_nothing_else() {
    let refused = |summary: &str| {
        let body = serde_json::json!({ "error_summary": summary });
        let refused = super::api::check(super::fake::reply(409, &body), "pages/x.wa");
        refused.unwrap_err().to_string()
    };
    let said = refused("path/disallowed_name/.. /My Novel/Chapter One");
    assert!(
        said.ends_with("Dropbox error path/disallowed_name/"),
        "{said}"
    );
    let long = refused(&"tag/".repeat(99));
    assert!(
        long.ends_with(&format!("error {}", "tag/".repeat(20))),
        "{long}"
    );
}

#[test]
fn only_a_reset_begins_a_listing_again() {
    for (status, summary, reset) in [
        (409, "reset/..", true),
        (409, "path/malformed_path/..", false),
        (409, "too_many_requests/..", false),
        (500, "reset/..", false),
    ] {
        let body = serde_json::json!({ "error_summary": summary });
        let reply = super::fake::reply(status, &body);
        assert_eq!(super::api::is_reset(&reply), reset, "{status} {summary}");
    }
}
