//! What the jar says, and a made-up cut for the other tests.

use wa_api::{CutEntry, CutList, CutPage};
use wa_domain::{Id, Timestamp};

use super::{emptying, leaving, meta, nothing, stuck, title, unreadable};

/// A cut from `now`, made an hour after the epoch.
pub fn cut(now: CutPage) -> CutEntry {
    CutEntry {
        id: Id::from_bytes([1; 16]),
        page: Id::from_bytes([2; 16]),
        now,
        title: "The Ferry".to_owned(),
        under: None,
        at: Timestamp::from_millis(3_600_000),
        words: 1_212,
        days_left: 90,
        excerpt: "The gulls".to_owned(),
        text: "The gulls".to_owned(),
    }
}

#[test]
fn a_row_says_how_long_how_old_and_where_the_page_is() {
    let day = 24 * 3_600_000;
    let now = Timestamp::from_millis(3_600_000 + day);
    assert_eq!(meta(&cut(CutPage::Here), now), "1,212 words · yesterday");
    assert_eq!(title(&cut(CutPage::Here)), "The Ferry");
    assert_eq!(title(&cut(CutPage::Trashed)), "The Ferry (in the trash)");
    assert_eq!(title(&cut(CutPage::Gone)), "The Ferry (deleted)");
}

#[test]
fn only_the_last_week_is_counted_down() {
    assert_eq!(leaving(90), None);
    assert_eq!(leaving(8), None, "eight");
    assert_eq!(leaving(7).as_deref(), Some("7 days left"));
    assert_eq!(leaving(1).as_deref(), Some("1 day left"));
}

#[test]
fn only_a_live_page_takes_its_cut_back() {
    assert_eq!(stuck(CutPage::Here), None);
    assert!(stuck(CutPage::Trashed).unwrap().contains("Restore"));
    assert!(stuck(CutPage::Gone).unwrap().contains("deleted"));
}

#[test]
fn unreadable_cuts_are_counted_and_go_with_the_rest() {
    assert_eq!(unreadable(0), None);
    let one = unreadable(1).unwrap();
    assert_eq!(
        one,
        "1 cut could not be read. It stays until you empty the jar."
    );
    let jar = |held, unreadable| {
        emptying(&CutList {
            cuts: vec![cut(CutPage::Here); held],
            unreadable,
        })
    };
    assert_eq!(jar(1, 0), "Emptying it deletes 1 cut.");
    assert_eq!(
        jar(3, 2),
        "Emptying it deletes 3 cuts, and 2 that could not be read."
    );
    assert_eq!(
        jar(0, 1),
        "Emptying it deletes 1 cut that could not be read."
    );
}

#[test]
fn an_empty_jar_says_when_nothing_is_kept() {
    assert!(nothing(true).contains("40 words"));
    assert!(nothing(false).contains("Settings"));
}
