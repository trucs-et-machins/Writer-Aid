use super::{asks_details, cursor_at, is_lens_key};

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
