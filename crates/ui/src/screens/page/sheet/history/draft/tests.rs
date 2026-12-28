//! What the form saves, what it still needs, and where it goes when the fact changed.

use wa_domain::{Extra, FieldChange, FieldValue, StoryMoment};

use super::super::super::changes::act::{Fact, Since};
use super::{A_NUMBER, Back, Draft, Purpose, SAY_BACK, SAY_WHEN, follow, near, offers_later};

const fn number(number: i64) -> FieldValue {
    FieldValue::Number(number)
}

fn change(day: i64, value: i64) -> FieldChange {
    FieldChange {
        from: StoryMoment::on(day),
        value: Some(number(value)),
        scene: None,
        extra: Extra::new(),
    }
}

fn on(day: i64) -> Since {
    Since {
        at: StoryMoment::on(day),
        scene: None,
    }
}

fn draft(purpose: Purpose) -> Draft {
    Draft {
        purpose,
        later: false,
        since: Some(on(5)),
        then: Some(number(2)),
        wrong: false,
        back: Back::Never,
    }
}

fn one() -> Fact {
    Fact {
        start: Some(number(1)),
        changes: Vec::new(),
    }
}

#[test]
fn the_form_says_what_is_missing() {
    let ask = |draft: Draft| draft.act(one()).err();
    assert_eq!(ask(draft(Purpose::Add)), None);
    let blank = draft(Purpose::Add);
    assert_eq!(
        ask(Draft {
            since: None,
            ..blank.clone()
        }),
        Some(SAY_WHEN)
    );
    assert_eq!(
        ask(Draft {
            back: Back::Unsaid,
            ..blank.clone()
        }),
        Some(SAY_BACK)
    );
    assert_eq!(
        ask(Draft {
            wrong: true,
            ..blank.clone()
        }),
        Some(A_NUMBER)
    );
    let hidden = Draft {
        wrong: true,
        later: true,
        ..blank
    };
    assert_eq!(ask(hidden), None, "the typed value is not used");
}

#[test]
fn each_purpose_does_its_own_thing() {
    let later = Draft {
        later: true,
        ..draft(Purpose::Add)
    };
    let moved = Fact {
        start: None,
        changes: vec![change(5, 1)],
    };
    assert_eq!(
        later.clone().act(one()),
        Ok(moved.clone()),
        "the start moves"
    );
    let more = later.act(moved.clone()).unwrap();
    assert_eq!(
        more.changes,
        [change(5, 1), change(5, 2)],
        "only for the first change"
    );
    let edited = draft(Purpose::Edit(0)).act(moved.clone()).unwrap();
    assert_eq!(edited.changes, [change(5, 2)]);
    let start = Draft {
        since: None,
        ..draft(Purpose::Start)
    };
    assert_eq!(
        start.act(moved).unwrap().start,
        Some(number(2)),
        "no date asked"
    );
    assert!(offers_later(Purpose::Add, &one()));
    assert!(!offers_later(Purpose::Add, &Fact::default()));
}

#[test]
fn a_form_follows_its_change_and_never_edits_another() {
    let seen = Fact {
        start: None,
        changes: vec![change(3, 1), change(6, 2)],
    };
    let mut now = seen.clone();
    now.changes.insert(0, change(1, 9));
    assert_eq!(follow(Purpose::Edit(1), &seen, &now), Purpose::Edit(2));
    now.changes.pop();
    assert_eq!(follow(Purpose::Edit(1), &seen, &now), Purpose::Add, "gone");
    assert_eq!(follow(Purpose::Start, &seen, &now), Purpose::Start);
}

#[test]
fn a_new_date_starts_near_the_story() {
    let scene = StoryMoment::on(40);
    assert_eq!(near(&Fact::default(), Some(&scene)).day, 40);
    let held = Fact {
        start: None,
        changes: vec![change(3, 1), change(6, 2)],
    };
    assert_eq!(near(&held, Some(&scene)).day, 6);
    assert_eq!(near(&Fact::default(), None).day, 0);
}
