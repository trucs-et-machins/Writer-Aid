//! Filter chips: AND across families, counts, offered chips.

use wa_api::{EditableMeta, TableRow};
use wa_domain::{
    Extra, FieldChange, FieldDef, FieldKey, FieldType, FieldValue, PageId, StoryMoment, Timestamp,
};

use super::{Chip, Filters, count, found, kept, offered};

fn key(name: &str) -> FieldKey {
    FieldKey::new(name).unwrap()
}

fn row(n: u8, title: &str, tags: &[&str], age: Option<i64>, scenes: u32) -> TableRow {
    let mut meta = EditableMeta {
        title: title.to_owned(),
        tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        ..EditableMeta::default()
    };
    if let Some(age) = age {
        meta.fields.insert(key("age"), FieldValue::Number(age));
    }
    meta.fields
        .insert(key("role"), FieldValue::Text("  ".to_owned()));
    TableRow {
        id: PageId::from_bytes([n; 16]),
        meta,
        updated: Timestamp::from_millis(i64::from(n)),
        scenes,
        trashed: n == 9,
    }
}

fn rows() -> Vec<TableRow> {
    vec![
        row(1, "Maren", &["family", "harbour"], Some(41), 3),
        row(2, "Iris", &["family"], None, 0),
        row(3, "Odalys", &["harbour"], Some(70), 1),
        row(9, "Anselm", &["family"], Some(12), 0),
    ]
}

fn titles(rows: &[&TableRow]) -> Vec<String> {
    rows.iter().map(|row| row.meta.title.clone()).collect()
}

#[test]
fn chips_combine_with_and_and_the_trash_stays_out() {
    let all = rows();
    let searched = found(&all, "");
    let mut filters = Filters::default();
    assert_eq!(
        titles(&kept(&searched, &filters)),
        ["Maren", "Iris", "Odalys"]
    );
    filters.toggle(&Chip::Tag("family".to_owned()));
    filters.toggle(&Chip::Has(key("age")));
    assert_eq!(titles(&kept(&searched, &filters)), ["Maren"]);
    filters.toggle(&Chip::NotTrashed);
    assert_eq!(titles(&kept(&searched, &filters)), ["Maren", "Anselm"]);
    filters.toggle(&Chip::Mentioned(false));
    assert_eq!(titles(&kept(&searched, &filters)), ["Anselm"]);
    filters.toggle(&Chip::Mentioned(true));
    assert_eq!(filters.mentioned, Some(true), "the other one goes off");
    assert_eq!(titles(&kept(&searched, &filters)), ["Maren"]);
    filters.toggle(&Chip::Mentioned(true));
    assert_eq!(filters.mentioned, None);
    filters = Filters::default();
    let named = found(&all, "dal");
    assert_eq!(
        titles(&kept(&named, &filters)),
        ["Odalys"],
        "with the search"
    );
}

#[test]
fn counts_say_what_turning_a_chip_on_would_leave() {
    let all = rows();
    let searched = found(&all, "");
    let mut filters = Filters::default();
    let family = Chip::Tag("family".to_owned());
    assert_eq!(count(&searched, &filters, &family), 2, "Maren and Iris");
    assert_eq!(count(&searched, &filters, &Chip::Mentioned(true)), 2);
    assert_eq!(count(&searched, &filters, &Chip::Mentioned(false)), 1);
    assert_eq!(
        count(&searched, &filters, &Chip::NotTrashed),
        3,
        "already on"
    );
    assert_eq!(
        count(&searched, &filters, &Chip::Has(key("role"))),
        0,
        "blank text"
    );
    filters.toggle(&Chip::Tag("harbour".to_owned()));
    assert_eq!(count(&searched, &filters, &family), 1, "Maren only");
    assert_ne!(filters, Filters::default());
}

#[test]
fn offered_chips_follow_what_rows_hold() {
    let all = rows();
    let def = |name: &str| FieldDef {
        key: key(name),
        label: name.to_owned(),
        ty: FieldType::Text,
        help: String::new(),
        extra: Extra::new(),
    };
    let chips = offered(&all, &[def("role"), def("age")]);
    assert_eq!(
        chips,
        [
            Chip::Tag("family".to_owned()),
            Chip::Tag("harbour".to_owned()),
            Chip::Has(key("age")),
            Chip::Mentioned(true),
            Chip::Mentioned(false),
            Chip::NotTrashed,
        ]
    );
}

#[test]
fn a_value_known_only_later_counts_as_filled() {
    let mut later = row(1, "Maren", &[], None, 0);
    let change = |value| FieldChange {
        from: StoryMoment::on(5),
        value,
        scene: None,
        extra: Extra::new(),
    };
    let grey = change(Some(FieldValue::Text("grey".to_owned())));
    later.meta.field_changes.insert(key("eyes"), vec![grey]);
    later
        .meta
        .field_changes
        .insert(key("home"), vec![change(None)]);
    let mut filters = Filters::default();
    filters.toggle(&Chip::Has(key("eyes")));
    assert!(filters.keeps(&later));
    filters.toggle(&Chip::Has(key("home")));
    assert!(!filters.keeps(&later), "nothing known is no value");
}
