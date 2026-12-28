use super::{Anchor, MarkKind};

const PASSAGE: &str = "old oak gate by the river";

fn gate() -> Anchor {
    Anchor::around(PASSAGE, 8..12).unwrap()
}

#[test]
fn surroundings_on_one_side_beat_a_copy_at_the_old_offset() {
    for (edited, kept) in [
        ("Now, a (gate); old oak gate;", "old oak gate"),
        ("Now, a (gate); gate by the river", "gate by the river"),
    ] {
        assert_eq!(edited.get(8..12), Some("gate"), "a copy where it was");
        let start = edited.find(kept).unwrap() + kept.find("gate").unwrap();
        assert_eq!(gate().locate(edited), Some(start..start + 4), "{edited}");
    }
}

#[test]
fn a_passage_may_take_4000_bytes_and_not_one_more() {
    let body = format!("{}x", "é".repeat(2000));
    let longest = Anchor::around(&body, 0..4000).unwrap();
    assert_eq!(longest.locate(&body), Some(0..4000), "found again");
    assert_eq!(Anchor::around(&body, 0..4001), None, "one byte more");
}

#[test]
fn only_setups_and_payoffs_belong_to_the_ledger() {
    let reading = MarkKind::ALL.map(MarkKind::is_story);
    assert_eq!(reading, [false; 5], "the revision queue");
    assert_eq!(MarkKind::STORY.map(MarkKind::is_story), [true; 2], "ledger");
}
