//! Facts by story date in the backup: format 3, the readable list, exact facts after a round
//! trip, and links that follow the new ids.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use proptest::prelude::{Just, Strategy, any};
    use proptest::{collection, option, prop_oneof, proptest};
    use serde_json::{Value, json};
    use wa_domain::{
        BackupOptions, ExportScope, FieldChanges, Page, PageId, Pin, Snapshot, SnapshotId,
        Timestamp, backup_has_pins, export_backup_with, read_backup, rebind,
    };

    type Pages = BTreeMap<PageId, Page>;
    type Files = Vec<(String, String)>;

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn page(number: u8, kind: &str, title: &str, more: Value) -> Page {
        let mut meta = json!({"kind": kind, "title": title, "rank": "V", "created": number,
            "updated": 1_764_000_000_000_i64});
        let Value::Object(more) = more else {
            panic!("an object of metadata");
        };
        meta.as_object_mut().unwrap().extend(more);
        serde_json::from_value(json!({"id": id(number), "meta": meta, "body": ""})).unwrap()
    }

    fn vault(pages: impl IntoIterator<Item = Page>) -> Pages {
        pages.into_iter().map(|page| (page.id, page)).collect()
    }

    fn snapshot(number: u8, page: &Page) -> Snapshot {
        serde_json::from_value(
            json!({"id": SnapshotId::from_bytes([number; 16]), "page": page.id,
            "label": "Then", "taken": 5, "meta": page.meta, "body": ""}),
        )
        .unwrap()
    }

    fn export(pages: &Pages, snapshots: &[Snapshot], pins: &[&Pin], scope: &ExportScope) -> Files {
        let held = snapshots.iter().map(|s| (s.id, s.clone())).collect();
        let options = BackupOptions {
            scope,
            app_version: "9.9.9",
            now: Timestamp::from_millis(0),
        };
        let files = export_backup_with(pages, &held, &[], pins, options);
        files.into_iter().map(|f| (f.path, f.content)).collect()
    }

    fn format(files: &Files) -> u32 {
        read_backup(files, Timestamp::from_millis(0))
            .format
            .unwrap()
    }

    fn grey() -> Value {
        json!({"field_changes": {"eyes": [{"from": {"day": 3},
            "value": {"type": "text", "value": "grey"}}]}})
    }

    #[test]
    fn only_facts_by_story_date_make_format_3() {
        let whole = ExportScope::Vault;
        let plain = page(1, "character", "Mira", json!({}));
        let dated = page(1, "character", "Mira", grey());
        let map = page(2, "map", "Coast", json!({}));
        let pin: Pin = serde_json::from_value(json!({"id": id(3), "map": id(2), "page": id(1),
            "x": 1, "y": 2, "created": 1, "updated": 1}))
        .unwrap();
        let before = vault([plain.clone(), map.clone()]);
        let after = vault([dated.clone(), map]);
        assert_eq!(format(&export(&before, &[], &[], &whole)), 1);
        assert_eq!(format(&export(&before, &[], &[&pin], &whole)), 2);
        let facts = export(&after, &[], &[], &whole);
        assert_eq!(format(&facts), 3);
        assert!(!backup_has_pins(&facts), "format 3 does not mean pins");
        let both = export(&after, &[], &[&pin], &whole);
        assert_eq!((format(&both), backup_has_pins(&both)), (3, true));
        let then = [snapshot(9, &dated)];
        assert_eq!(
            format(&export(&before, &then, &[], &whole)),
            3,
            "a snapshot alone"
        );
        let other = ExportScope::Pages { ids: vec![id(2)] };
        assert_eq!(
            format(&export(&after, &then, &[], &other)),
            1,
            "facts of pages left out do not count"
        );
    }

    /// Mira with changes of each kind, her template, a place and the calendar in use.
    fn told() -> Pages {
        let text = |value: &str| json!({"type": "text", "value": value});
        let link = |number: u8| json!({"type": "link", "value": id(number)});
        let mira = json!({
            "fields": {"changes": text("a"), "field-changes": text("b")},
            "field_changes": {
                "scar": [{"from": {"day": 13}, "value": text("chin\n\"left\"")}],
                "home": [{"from": {"day": 40}}, {"from": {"day": 13}, "value": link(2)},
                    {"from": {"day": 41}, "value": {"type": "links", "value": [id(2), id(9)]}}],
                "eyes": [{"from": {"day": 13, "time": "evening"}, "value": text("grey")}],
            },
        });
        let field =
            |key: &str, label: &str| json!({"key": key, "label": label, "ty": {"type": "text"}});
        let sheet = json!({"template": {"kind": "character", "behavior": "bible",
            "fields": [field("eyes", "Eyes"), field("home", "Home")]}});
        let calendar = |month: &str| {
            json!({"months": [{"name": month, "days": 30}], "weekdays": [],
            "first_year": 312})
        };
        let copy = json!({"calendar": calendar("Wrong"), "tags": ["conflict"]});
        vault([
            page(1, "character", "Mira", mira),
            page(2, "place", "Port Vale", json!({})),
            page(3, "template", "Characters", sheet),
            page(4, "calendar", "Other", copy),
            page(5, "calendar", "Used", json!({"calendar": calendar("Thaw")})),
        ])
    }

    #[test]
    fn a_readable_list_names_field_date_and_value() {
        let files = export(&told(), &[], &[], &ExportScope::Vault);
        let (_, mira) = files
            .iter()
            .find(|(path, _)| path.contains("Mira"))
            .unwrap();
        let want = "changes: \"a\"\nfield-field-changes: \"b\"\nfield-changes:\n  \
            - \"Eyes, from 14 Thaw, Year 312 · evening: grey\"\n  \
            - \"Home, from 14 Thaw, Year 312: [[Port Vale]]\"\n  \
            - \"scar, from 14 Thaw, Year 312: chin\\n\\\"left\\\"\"\n  \
            - \"Home, from 11 Thaw, Year 313: nothing known\"\n  \
            - \"Home, from 12 Thaw, Year 313: [[Port Vale]], (missing page)\"\nid: ";
        assert!(mira.contains(want), "{mira}");
    }

    #[test]
    fn an_import_ignores_the_readable_list() {
        let files = export(&told(), &[], &[], &ExportScope::Vault);
        let edited: Files = files
            .iter()
            .map(|(path, text)| (path.clone(), text.replace("- \"Eyes, from", "- [odd: Eyes")))
            .collect();
        assert_ne!(files, edited, "the list was edited");
        let now = Timestamp::from_millis(0);
        let read = read_backup(&edited, now);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        assert_eq!(read, read_backup(&files, now));
    }

    /// Random changes whose links and scenes are pages 1 to 5, of which 5 is not in the vault.
    fn changes() -> impl Strategy<Value = Value> {
        let to = || (1..6_u8).prop_map(id);
        let value = prop_oneof![
            "(?s).{0,8}".prop_map(|text| json!({"type": "text", "value": text})),
            any::<i64>().prop_map(|number| json!({"type": "number", "value": number})),
            to().prop_map(|page| json!({"type": "link", "value": page})),
            collection::vec(to(), 0..3).prop_map(|all| json!({"type": "links", "value": all})),
        ];
        let day = prop_oneof![Just(i64::MIN), Just(i64::MAX), -50..50_i64];
        let one = (day, "\\PC{0,5}", option::of(value), option::of(to()));
        let one = one.prop_map(|(day, time, value, scene)| {
            json!({"from": {"day": day, "time": time, "later": 1}, "value": value,
                "scene": scene, "hue": [2]})
        });
        let list = collection::vec(one, 0..4);
        collection::btree_map("(eyes|home|title|changes|field-changes)", list, 0..4)
            .prop_map(|all| json!(all))
    }

    /// `changes` with pages 1 to 4 under their new ids.
    fn moved(changes: &FieldChanges) -> FieldChanges {
        let text = serde_json::to_string(changes).unwrap();
        let text = (1..5_u8).fold(text, |text, n| {
            text.replace(&id(n).to_string(), &id(n + 100).to_string())
        });
        serde_json::from_str(&text).unwrap()
    }

    proptest! {
        #[test]
        fn facts_come_back_exactly_with_links_on_the_new_ids(
            all in collection::vec(changes(), 4),
            then in changes(),
        ) {
            let pages = vault((1..5_u8).zip(all).map(|(number, changes)| {
                page(number, "note", &format!("P{number}"), json!({"field_changes": changes}))
            }));
            let was = page(1, "note", "P1", json!({"field_changes": then}));
            let taken = snapshot(9, &was);
            let files = export(&pages, std::slice::from_ref(&taken), &[], &ExportScope::Vault);
            let read = read_backup(&files, Timestamp::from_millis(0));
            assert!(read.skipped.is_empty(), "{:?}", read.skipped);
            let ids = (1..5_u8).map(|n| (id(n), id(n + 100))).collect();
            let (back, snapshots) = rebind(read, &ids, &BTreeMap::from([(taken.id, taken.id)]));
            assert_eq!(back.len(), 4);
            for page in back {
                let old = pages.values().find(|old| old.meta.title == page.meta.title).unwrap();
                assert_eq!(page.meta.field_changes, moved(&old.meta.field_changes));
            }
            assert_eq!(snapshots[0].meta.field_changes, moved(&was.meta.field_changes));
        }
    }
}
