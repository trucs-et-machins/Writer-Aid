//! Sorting: numbers as numbers, empty cells last both ways, ties by title; link cells read titles.

use wa_api::{Column, EditableMeta, TableRow, TableSort, TitleEntry};
use wa_domain::{
    Extra, FieldChange, FieldKey, FieldValue, KindKey, PageId, StoryMoment, Timestamp,
};

use super::{Context, lines};

fn age() -> Column {
    Column::Field(FieldKey::new("age").unwrap())
}

fn row(n: u8, title: &str, age: Option<i64>) -> TableRow {
    let mut meta = EditableMeta {
        title: title.to_owned(),
        ..EditableMeta::default()
    };
    if let Some(age) = age {
        meta.fields
            .insert(FieldKey::new("age").unwrap(), FieldValue::Number(age));
    }
    TableRow {
        id: PageId::from_bytes([n; 16]),
        meta,
        updated: Timestamp::from_millis(i64::from(n) * 1000),
        scenes: u32::from(n),
        trashed: false,
    }
}

fn order(rows: &[TableRow], sort: Option<&TableSort>) -> Vec<String> {
    let refs: Vec<&TableRow> = rows.iter().collect();
    let cx = Context {
        titles: &[],
        now: Timestamp::from_millis(10_000),
    };
    lines(&refs, &[age()], sort, &cx)
        .into_iter()
        .map(|line| line.title)
        .collect()
}

#[test]
fn numbers_sort_as_numbers_and_blanks_stay_last() {
    let rows = [
        row(1, "maren", Some(41)),
        row(2, "Iris", None),
        row(3, "Odalys", Some(9)),
        row(4, "", Some(9)),
    ];
    assert_eq!(order(&rows, None), ["Iris", "maren", "Odalys", "Untitled"]);
    let up = TableSort {
        column: age(),
        descending: false,
    };
    assert_eq!(
        order(&rows, Some(&up)),
        ["Odalys", "Untitled", "maren", "Iris"],
        "9 before 41; ties by title; blank last"
    );
    let down = TableSort {
        column: age(),
        descending: true,
    };
    assert_eq!(
        order(&rows, Some(&down)),
        ["maren", "Odalys", "Untitled", "Iris"],
        "blank still last"
    );
    let latest = TableSort {
        column: Column::Edited,
        descending: true,
    };
    assert_eq!(
        order(&rows, Some(&latest))[0],
        "Untitled",
        "row 4 is newest"
    );
}

#[test]
fn cells_follow_the_shown_columns_and_name_linked_pages() {
    let home = PageId::from_bytes([8; 16]);
    let titles = [TitleEntry {
        id: home,
        title: "Gullmere".to_owned(),
        kind: KindKey::new("place").unwrap(),
        aliases: Vec::new(),
    }];
    let mut maren = row(1, "Maren", Some(41));
    let key = FieldKey::new("home").unwrap();
    maren
        .meta
        .fields
        .insert(key.clone(), FieldValue::Link(home));
    maren.meta.tags = vec!["family".to_owned(), "harbour".to_owned()];
    let cx = Context {
        titles: &titles,
        now: Timestamp::from_millis(1000),
    };
    let shown = [Column::Field(key), Column::Tags, age(), Column::Scenes];
    let line = lines(&[&maren], &shown, None, &cx).remove(0);
    assert_eq!(line.cells, ["Gullmere", "family, harbour", "41", "1"]);
}

#[test]
fn a_thousand_rows_are_filtered_and_sorted_quickly() {
    use std::time::{Duration, Instant};

    use crate::screens::wiki::table::filter::{Filters, found, kept};

    let rows: Vec<TableRow> = (0..1000_u32)
        .map(|n| {
            let mut row = row(0, &format!("Wick {n}"), Some(i64::from(n % 97)));
            row.id = PageId::from_bytes([u8::try_from(n % 251).unwrap(); 16]);
            row.meta.tags = vec![format!("t{}", n % 7)];
            row
        })
        .collect();
    let cx = Context {
        titles: &[],
        now: Timestamp::from_millis(10_000),
    };
    let shown = [age(), Column::Tags, Column::Scenes, Column::Edited];
    let sort = TableSort {
        column: age(),
        descending: true,
    };
    let started = Instant::now();
    for _ in 0..10 {
        let searched = found(&rows, "wick");
        let kept = kept(&searched, &Filters::default());
        let lines = lines(&kept, &shown, Some(&sort), &cx);
        assert_eq!(lines.len(), 1000);
    }
    let took = started.elapsed() / 10;
    assert!(took < Duration::from_millis(250), "one pass in {took:?}");
}

#[test]
fn a_field_that_changes_shows_its_path_and_sorts_by_its_start() {
    let key = FieldKey::new("age").unwrap();
    let mut rows = [
        row(1, "Maren", Some(41)),
        row(2, "Iris", None),
        row(3, "Odalys", Some(9)),
    ];
    for row in &mut rows[..2] {
        let grown = FieldChange {
            from: StoryMoment::on(5),
            value: Some(FieldValue::Number(1)),
            scene: None,
            extra: Extra::new(),
        };
        row.meta.field_changes.insert(key.clone(), vec![grown]);
    }
    let refs: Vec<&TableRow> = rows.iter().collect();
    let cx = Context {
        titles: &[],
        now: Timestamp::from_millis(10_000),
    };
    let up = TableSort {
        column: age(),
        descending: false,
    };
    let shown: Vec<(String, bool)> = lines(&refs, &[age()], Some(&up), &cx)
        .into_iter()
        .map(|line| (line.cells[0].clone(), line.changing == [key.clone()]))
        .collect();
    let expected = [
        ("9", false),
        ("41 \u{2192} 1", true),
        ("nothing known \u{2192} 1", true),
    ];
    assert_eq!(
        shown,
        expected.map(|(words, changes)| (words.to_owned(), changes))
    );
}
