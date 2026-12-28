use wa_api::CutSpot;
use wa_domain::Id;

use super::{ASKED, PutBack, Step, arrived, ask, forget, step};

fn back() -> PutBack {
    PutBack {
        cut: Id::from_bytes([1; 16]),
        page: Id::from_bytes([2; 16]),
        text: "The gulls had gone.".to_owned(),
    }
}

fn spot(sure: bool) -> CutSpot {
    CutSpot {
        at: 4,
        insert: "\n\nThe gulls had gone.".to_owned(),
        sure,
    }
}

#[test]
fn a_request_is_taken_once_and_a_lock_drops_it() {
    ask(back());
    assert_eq!(ASKED.take(), Some(back()));
    assert_eq!(ASKED.take(), None, "taken");
    ask(back());
    forget();
    assert_eq!(ASKED.take(), None, "dropped");
}

#[test]
fn only_its_own_page_gets_it_and_loading_is_waited_for() {
    let wanted = back();
    assert_eq!(arrived(&wanted, None, false), None, "loading");
    assert_eq!(arrived(&wanted, Some(wanted.page), false), Some(true));
    let other = Id::from_bytes([3; 16]);
    assert_eq!(arrived(&wanted, Some(other), false), Some(false));
    assert_eq!(arrived(&wanted, None, true), Some(false), "not there");
}

#[test]
fn it_is_inserted_only_into_the_text_the_place_was_found_in() {
    let text = back().text;
    let insert = Step::Insert(4, spot(true).insert);
    assert_eq!(step(&text, "Two.", "Two.", spot(true), false), insert);
    let typed = step(&text, "Two.", "Two. More", spot(true), false);
    assert_eq!(typed, Step::Again);
}

#[test]
fn a_place_that_is_gone_is_asked_about_until_the_writer_agrees_to_the_end() {
    let text = back().text;
    let asked = step(&text, "New.", "New.", spot(false), false);
    assert_eq!(asked, Step::Doubt);
    let agreed = step(&text, "New.", "New.", spot(false), true);
    assert_eq!(agreed, Step::Insert(4, spot(false).insert));
}

#[test]
fn a_passage_already_on_the_page_is_never_inserted_again() {
    let text = back().text;
    let body = format!("One.\n\n{text}\n\nTwo.");
    for (sure, at_end) in [(true, false), (false, false), (false, true)] {
        let done = step(&text, &body, &body, spot(sure), at_end);
        assert_eq!(done, Step::There, "sure {sure}, end {at_end}");
    }
}
