//! Settings files round-trip, and files from older versions still load.

use super::{
    EditorPrefs, Hat, KeyboardLearning, LayoutPrefs, LensLanguage, MarksInEditor, Markup, Settings,
    Spelling, Typography,
};

#[test]
fn french_typography_round_trips() {
    let mut settings = Settings::default();
    settings.editor.typography = Typography::French;
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"typography\":\"french\""), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
}

#[test]
fn a_file_from_before_french_typography_still_loads() {
    let old = r#"{"theme":"dark","editor":{"font":"sans","font_size":22,"focus_mode":true,
        "typewriter":false},"auto_lock_minutes":15,"privacy_shield":false}"#;
    let settings: Settings = serde_json::from_str(old).unwrap();
    assert_eq!(settings.editor.typography, Typography::English, "off");
    assert_eq!(settings.editor.font_size, 22);
    assert_eq!(settings.auto_lock_minutes, 15);
    assert_eq!(EditorPrefs::default().typography, Typography::English);
}

#[test]
fn lens_language_round_trips_and_defaults_to_auto() {
    let mut settings = Settings::default();
    assert_eq!(settings.editor.lens_language, LensLanguage::Auto);
    settings.editor.lens_language = LensLanguage::French;
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"lens_language\":\"french\""), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    let old = r#"{"theme":"light","editor":{"font":"serif","font_size":19,"focus_mode":false,
        "typewriter":true,"typography":"french"},"auto_lock_minutes":5,"privacy_shield":true}"#;
    let loaded: Settings = serde_json::from_str(old).unwrap();
    assert_eq!(loaded.editor.lens_language, LensLanguage::Auto, "guessed");
    assert_eq!(
        loaded.editor.markup,
        Markup::Hidden,
        "rendered Markdown starts on"
    );
    assert_eq!(
        loaded.editor.spelling,
        Spelling::English,
        "English spelling"
    );
    assert_eq!(
        loaded.editor.typography,
        Typography::French,
        "the rest is kept"
    );
}

#[test]
fn layout_round_trips_and_defaults_when_missing() {
    let settings = Settings {
        layout: LayoutPrefs {
            list_width: 280,
            details_width: 360,
            details_folded: true,
        },
        ..Settings::default()
    };
    let json = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    let old = r#"{"theme":"light","editor":{"font":"serif","font_size":19,"focus_mode":false,
        "typewriter":false},"auto_lock_minutes":5,"privacy_shield":true}"#;
    let loaded: Settings = serde_json::from_str(old).unwrap();
    assert_eq!(loaded.layout, LayoutPrefs::default(), "older file");
    assert_eq!(loaded.editor.marks, MarksInEditor::Shown, "marks shown");
    assert_eq!(loaded.editor.hat, Hat::Edit, "older files start in Edit");
    let partial: LayoutPrefs = serde_json::from_str(r#"{"details_folded":true}"#).unwrap();
    assert_eq!(partial.list_width, 320, "missing keys keep their defaults");
}

#[test]
fn starting_hat_round_trips() {
    let mut settings = Settings::default();
    settings.editor.hat = Hat::Draft;
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"hat\":\"draft\""), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
}

#[test]
fn the_old_markdown_switch_becomes_hidden_or_shown_everywhere() {
    let on: Markup = serde_json::from_str("\"rendered\"").unwrap();
    let off: Markup = serde_json::from_str("\"shown\"").unwrap();
    assert_eq!((on, off), (Markup::Hidden, Markup::Everywhere), "on, off");
    let mut settings = Settings::default();
    settings.editor.markup = Markup::Plain;
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"markup\":\"plain\""), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
}

#[test]
fn keyboard_learning_starts_refused_and_round_trips() {
    let old = r#"{"theme":"light","editor":{"font":"serif","font_size":19,"focus_mode":false,
        "typewriter":false},"auto_lock_minutes":5,"privacy_shield":true}"#;
    let loaded: Settings = serde_json::from_str(old).unwrap();
    assert_eq!(
        loaded.keyboard_learning,
        KeyboardLearning::Refused,
        "older files ask too"
    );
    let settings = Settings {
        keyboard_learning: KeyboardLearning::Allowed,
        ..Settings::default()
    };
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"keyboard_learning\":\"allowed\""), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
}

#[test]
fn wiki_tables_round_trip_and_stay_out_of_old_files() {
    use wa_domain::{FieldKey, KindKey};

    use super::table::{Column, TableSort, TableView};

    let mut settings = Settings::default();
    let plain = serde_json::to_string(&settings).unwrap();
    assert!(!plain.contains("tables"), "{plain}");
    let age = Column::Field(FieldKey::new("age").unwrap());
    let view = TableView {
        order: vec![Column::Edited, age.clone()],
        hidden: vec![Column::Tags],
        sort: Some(TableSort {
            column: age,
            descending: true,
        }),
    };
    settings
        .tables
        .insert(KindKey::new("character").unwrap(), view);
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains(r#"{"column":"field","key":"age"}"#), "{json}");
    assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    let old: Settings = serde_json::from_str(&plain).unwrap();
    assert!(old.tables.is_empty(), "missing reads as no tables");
}
