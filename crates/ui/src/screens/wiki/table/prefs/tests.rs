//! Column order, hiding and sorting, and their round trip through the settings file.

use wa_api::{Column, Settings, TableView};
use wa_domain::{Extra, FieldDef, FieldKey, FieldType, KindKey};

use super::{ordered, shift, shown, sort_by, toggle};

fn def(key: &str) -> FieldDef {
    FieldDef {
        key: FieldKey::new(key).unwrap(),
        label: key.to_uppercase(),
        ty: FieldType::Text,
        help: String::new(),
        extra: Extra::new(),
    }
}

fn field(key: &str) -> Column {
    Column::Field(FieldKey::new(key).unwrap())
}

#[test]
fn the_usual_order_is_fields_then_tags_scenes_edited() {
    let fields = [def("role"), def("age")];
    assert_eq!(
        shown(&TableView::default(), &fields),
        [
            field("role"),
            field("age"),
            Column::Tags,
            Column::Scenes,
            Column::Edited
        ]
    );
}

#[test]
fn moving_and_hiding_keep_new_fields_and_drop_gone_ones() {
    let fields = [def("role"), def("age")];
    let mut view = TableView::default();
    shift(&mut view, &fields, &Column::Edited, true);
    shift(&mut view, &fields, &field("role"), true);
    assert_eq!(view.order.first(), Some(&field("role")), "already first");
    shift(&mut view, &fields, &field("age"), true);
    toggle(&mut view, &Column::Tags);
    assert_eq!(
        shown(&view, &fields),
        [field("age"), field("role"), Column::Edited, Column::Scenes]
    );
    toggle(&mut view, &Column::Tags);
    assert!(view.hidden.is_empty(), "shown again");
    let later = [def("age"), def("home")];
    assert_eq!(
        ordered(&view, &later),
        [
            field("age"),
            Column::Tags,
            Column::Edited,
            Column::Scenes,
            field("home")
        ],
        "role left the template; home is new, so it comes last"
    );
}

#[test]
fn sorting_the_same_column_again_turns_it_round() {
    let mut view = TableView::default();
    sort_by(&mut view, Column::Scenes);
    assert!(!view.sort.as_ref().unwrap().descending);
    sort_by(&mut view, Column::Scenes);
    assert!(view.sort.as_ref().unwrap().descending);
    sort_by(&mut view, Column::Scenes);
    assert!(!view.sort.as_ref().unwrap().descending, "and back");
    sort_by(&mut view, Column::Title);
    let sort = view.sort.clone().unwrap();
    assert_eq!((sort.column, sort.descending), (Column::Title, false));
}

#[test]
fn a_table_view_is_kept_per_kind_in_the_settings_file() {
    let fields = [def("role"), def("age")];
    let mut view = TableView::default();
    shift(&mut view, &fields, &field("age"), true);
    toggle(&mut view, &Column::Edited);
    sort_by(&mut view, field("age"));
    let mut settings = Settings::default();
    let character = KindKey::new("character").unwrap();
    settings.tables.insert(character.clone(), view.clone());
    let json = serde_json::to_string(&settings).unwrap();
    assert!(!json.contains("ROLE"), "keys only, never labels: {json}");
    let back: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(back.tables.get(&character), Some(&view));
    let place = KindKey::new("place").unwrap();
    assert_eq!(
        back.tables.get(&place),
        None,
        "other kinds keep the default"
    );
}
