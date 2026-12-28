use super::{CUT_DAYS, Cut, CutDays, CutId};
use crate::ids::PageId;
use crate::page::Extra;
use crate::time::{DayKey, Timestamp};

fn cut(body: &str, text: &str) -> (Cut, String) {
    let start = body.find(text).unwrap();
    let range = start..start + text.len();
    let (before, after) = Cut::context(body, &range).unwrap();
    let cut = Cut {
        id: CutId::from_bytes([1; 16]),
        page: PageId::from_bytes([2; 16]),
        title: "Scene".to_owned(),
        text: text.to_owned(),
        before,
        after,
        at: Timestamp::from_millis(0),
        day: 1,
        extra: Extra::new(),
    };
    (cut, body.replacen(text, "", 1))
}

const BODY: &str =
    "One by one the lamps went out.\n\nThe gulls had gone.\n\nMara came down to the quay.";

#[test]
fn a_cut_goes_back_where_it_was() {
    let (cut, rest) = cut(BODY, "The gulls had gone.");
    let at = cut.place(&rest).unwrap();
    let mut back = rest;
    back.insert_str(at, &cut.fitted(&back, at));
    assert_eq!(back, BODY, "the very same page");
}

#[test]
fn the_place_is_found_from_one_side_and_never_guessed() {
    let (cut, rest) = cut(BODY, "The gulls had gone.");
    let tidy = rest.replace("\n\n\n\n", "\n\n");
    let at = cut.place(&tidy).expect("blank lines tidied");
    let mut back = tidy;
    back.insert_str(at, &cut.fitted(&back, at));
    assert_eq!(back, BODY, "with its blank lines");
    let before = rest.replace("Mara came down", "Tom ran up");
    let end_of_lamps = before.find("out.").unwrap() + 4;
    let found = cut.place(&before).unwrap();
    assert!(found >= end_of_lamps, "after the lamps");
    assert_eq!(cut.place("All of it is new."), None, "gone");
    assert_eq!(cut.place(&format!("{rest}{rest}")), None, "twice");
    assert_eq!(cut.place(""), None, "an empty page is another page");
}

#[test]
fn a_page_cut_whole_takes_it_back_only_while_empty() {
    let (cut, rest) = cut("Everything.", "Everything.");
    assert_eq!(cut.place(&rest), Some(0));
    assert_eq!(cut.place("Begun again."), None);
}

#[test]
fn a_date_counts_once_however_the_clock_jumps() {
    let mut days = CutDays::default();
    let dates = [20_000, 20_001, 99_999, 20_001, 0, 20_002, 99_999, 0];
    let new: Vec<bool> = dates.map(|day| days.see(DayKey::new(day))).to_vec();
    assert_eq!(new, [true, true, true, false, true, true, false, false]);
    assert_eq!(days.today(), 5);
}

#[test]
fn a_lost_count_makes_no_cut_older() {
    let (mut cut, _) = cut(BODY, "The gulls had gone.");
    cut.day = 57;
    let mut days = CutDays::after_loss(57);
    days.see(DayKey::new(20_000));
    assert_eq!(cut.days_left(days.today()), CUT_DAYS);
}

#[test]
fn a_cut_has_ninety_days() {
    let (cut, _) = cut(BODY, "The gulls had gone.");
    assert_eq!(cut.days_left(90), 1, "the last one");
    assert_eq!(cut.days_left(91), 0, "over");
}

#[test]
fn at_the_end_it_is_a_paragraph() {
    let (cut, _) = cut(BODY, "The gulls had gone.");
    for (body, gap) in [("", ""), ("A.", "\n\n"), ("A.\n", "\n"), ("A.\n\n", "")] {
        assert_eq!(cut.at_end(body), format!("{gap}{}", cut.text), "{body:?}");
    }
}
