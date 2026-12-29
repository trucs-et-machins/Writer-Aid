use wa_domain::PageId;

use super::{asks_details, cursor_at, is_lens_key, sheet_after_move};

fn page(last: &str) -> PageId {
    PageId::parse(&format!("0000000000000000000000000{last}")).unwrap()
}

#[test]
fn another_page_closes_the_sheet_unless_asked() {
    assert_eq!(
        sheet_after_move(Some(page("1")), page("2"), false),
        Some(false),
        "a link closes it"
    );
    assert_eq!(
        sheet_after_move(Some(page("1")), page("2"), true),
        Some(true),
        "an address with ?details opens it"
    );
}

#[test]
fn the_same_or_first_page_keeps_the_sheet() {
    assert_eq!(
        sheet_after_move(Some(page("1")), page("1"), true),
        None,
        "same page"
    );
    assert_eq!(sheet_after_move(None, page("1"), false), None, "first load");
}

#[test]
fn details_can_be_asked_for() {
    assert!(asks_details("?details"));
    assert!(asks_details("?details?theme=dark"));
    assert!(!asks_details("?theme=dark"));
}

#[test]
fn lens_shortcut_is_ctrl_shift_e() {
    assert!(is_lens_key("E", true), "ctrl shift e");
    assert!(is_lens_key("e", true), "caps lock");
    assert!(!is_lens_key("e", false), "other modifiers");
    assert!(!is_lens_key("k", true), "another key");
}

#[test]
fn at_reads_the_offset() {
    assert_eq!(cursor_at("?at=120"), Some(120), "plain");
    assert_eq!(cursor_at("?at=12?theme=dark"), Some(12), "sloppy");
    assert_eq!(cursor_at("?theme=dark&at=7"), Some(7), "later");
    assert_eq!(cursor_at("?at=x"), None, "not a number");
    assert_eq!(cursor_at(""), None, "none");
}
