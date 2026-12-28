use super::Relation;
use crate::ids::{PageId, RelationId};
use crate::page::Extra;
use crate::time::Timestamp;

const FROM: PageId = PageId::from_bytes([1; 16]);
const TO: PageId = PageId::from_bytes([2; 16]);
const OTHER: PageId = PageId::from_bytes([3; 16]);

/// One thing changed in a relationship.
type Change = fn(&mut Relation);

fn mentor() -> Relation {
    Relation {
        id: RelationId::from_bytes([9; 16]),
        from: FROM,
        to: TO,
        label: "mentor of".to_owned(),
        back: "student of".to_owned(),
        note: String::new(),
        start: Some(1),
        end: Some(5),
        conflict: false,
        created: Timestamp::from_millis(1),
        updated: Timestamp::from_millis(2),
        extra: Extra::new(),
    }
}

#[test]
fn a_relationship_touches_its_two_ends_and_no_other_page() {
    let touched = [FROM, TO, OTHER].map(|page| mentor().touches(page));
    assert_eq!(touched, [true, true, false]);
}

#[test]
fn a_change_the_writer_can_read_makes_it_say_something_else() {
    let edits: [(&str, Change); 7] = [
        ("from", |it| it.from = OTHER),
        ("to", |it| it.to = OTHER),
        ("label", |it| it.label.push('!')),
        ("back", |it| it.back.push('!')),
        ("note", |it| it.note.push('!')),
        ("start", |it| it.start = None),
        ("end", |it| it.end = Some(6)),
    ];
    for (what, change) in edits {
        let mut changed = mentor();
        change(&mut changed);
        assert!(!mentor().says_same(&changed), "{what}");
    }
    let resaved = Relation {
        updated: Timestamp::from_millis(3),
        conflict: true,
        ..mentor()
    };
    assert!(
        mentor().says_same(&resaved),
        "times and the flag do not count"
    );
}
