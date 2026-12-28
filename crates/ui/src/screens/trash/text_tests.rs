//! The words of the trash screens.

use wa_api::{Crumb, Goes, ParentNow, Restored, TrashEntry};
use wa_domain::{Behavior, KindKey, PageId, Timestamp};

use super::super::ask::Asked;
use super::{Outcome, also, headline, meta, needed, outcome, place, restored_line, summary, taken};

fn entry(with: u32, purges: u32, parent: ParentNow) -> TrashEntry {
    let id = PageId::from_bytes([1; 16]);
    TrashEntry {
        id,
        title: "Tide".to_owned(),
        kind: KindKey::new("chapter").unwrap(),
        behavior: Behavior::Manuscript,
        trashed: Timestamp::from_millis(0),
        crumbs: vec![Crumb {
            id,
            title: "Book".to_owned(),
        }],
        parent,
        conflict: false,
        excerpt: String::new(),
        words: 1,
        with,
        purges,
        snapshots: 0,
        goes: Goes::Itself,
        seen: String::new(),
    }
}

#[test]
fn an_entry_says_what_it_was_and_where() {
    let here = entry(2, 3, ParentNow::Here);
    let later = Timestamp::from_millis(86_400_000);
    assert_eq!(meta(&here, later), "Chapter · trashed yesterday · 1 word");
    assert_eq!(place(&here), "Was in Book");
    assert_eq!(also(&here).unwrap(), "With 2 pages below it");
    assert_eq!(also(&entry(0, 1, ParentNow::Here)), None);
    let trashed = place(&entry(0, 1, ParentNow::Trashed));
    assert_eq!(trashed, "Was in Book, now in the trash too");
    let gone = place(&entry(0, 1, ParentNow::Gone));
    assert_eq!(gone, "Was in the binder, under a page that is gone");
    let capture = TrashEntry {
        behavior: Behavior::Capture,
        ..entry(0, 1, ParentNow::Top)
    };
    assert_eq!(place(&capture), "Was in the Inbox");
}

#[test]
fn pages_another_entry_takes_along_count_once() {
    let inner = TrashEntry {
        goes: Goes::WithAnother,
        ..entry(0, 1, ParentNow::Trashed)
    };
    let list = [entry(1, 3, ParentNow::Here), inner];
    assert!(summary(&list).starts_with("3 pages, newest first."));
    let all = Asked::All(list.to_vec());
    assert_eq!(all.entries().len(), 1, "one deletion takes both");
    assert!(taken(&all)[0].starts_with("3 pages go, with their marks"));
}

#[test]
fn the_question_names_everything_that_goes() {
    let plain = Asked::One(Box::new(entry(0, 1, ParentNow::Here)));
    assert_eq!(headline(&plain), "Delete “Tide” for good?");
    assert_eq!(
        taken(&plain),
        ["1 page goes, with its marks, pins, relationships, notes and pictures."]
    );
    let more = TrashEntry {
        snapshots: 4,
        ..entry(1, 3, ParentNow::Here)
    };
    let lines = taken(&Asked::One(Box::new(more)));
    assert!(lines[0].starts_with("3 pages and 4 snapshots go,"));
    assert!(lines[1].starts_with("That counts 1 page below it that was trashed at another"));
}

#[test]
fn a_restore_says_where_the_page_went() {
    let back = |parent, pages| Restored {
        pages: vec![PageId::from_bytes([1; 16]); pages],
        trashed: Timestamp::from_millis(0),
        demoted: Vec::new(),
        parent,
    };
    let page = entry(1, 2, ParentNow::Here);
    let line = restored_line(&page, &back(ParentNow::Here, 2));
    assert_eq!(line, "Back where it was, with 1 page below it.");
    let alone = restored_line(&page, &back(ParentNow::Trashed, 1));
    assert!(alone.contains("still in the trash"), "{alone}");
    let gone = restored_line(&page, &back(ParentNow::Gone, 1));
    assert!(gone.contains("is gone"), "{gone}");
}

#[test]
fn a_deletion_says_what_really_happened() {
    let done = Outcome {
        deleted: 3,
        ..Outcome::default()
    };
    assert!(done.all());
    assert_eq!(outcome(done), "3 pages deleted for good.");
    let mixed = Outcome {
        deleted: 0,
        changed: 1,
        elsewhere: 2,
        failed: 0,
        stopped: true,
    };
    assert!(!mixed.all());
    let line = outcome(mixed);
    assert!(
        line.starts_with("Nothing deleted. One changed since you looked"),
        "{line}"
    );
    assert!(
        line.contains("2 were already deleted on another device."),
        "{line}"
    );
    assert!(
        line.ends_with("Stopped: the rest is still in the trash."),
        "{line}"
    );
}

#[test]
fn a_template_in_use_says_why_it_stays() {
    let held = TrashEntry {
        goes: Goes::NotYet,
        ..entry(0, 1, ParentNow::Top)
    };
    assert!(needed(&held).is_some());
    let all = Asked::All(vec![held, entry(0, 1, ParentNow::Top)]);
    assert_eq!(all.entries().len(), 1);
    assert!(taken(&all)[1].starts_with("Templates that other pages still use stay"));
}
