//! Facts by story date (ADR 0038) between devices: two that edit one sheet, and a
//! page deleted elsewhere. A passphrase change: `rekey/facts.rs`.

use wa_api::{AllTitles, EditableMeta, GetPage, PurgePage, SaveMeta, TitleEntry, TrashPage};
use wa_domain::{Extra, FieldChange, FieldKey, FieldValue, PageId, StoryMoment};

use super::Device;
use super::lineage::{pair, settle};
use super::remote::Cloud;

fn eyes() -> FieldKey {
    FieldKey::new("eyes").unwrap()
}

fn text(value: &str) -> FieldValue {
    FieldValue::Text(value.to_owned())
}

fn from(day: i64, value: &str) -> FieldChange {
    FieldChange {
        from: StoryMoment::on(day),
        value: Some(text(value)),
        scene: None,
        extra: Extra::new(),
    }
}

/// Pages whose title starts with `start`.
pub(super) fn named(device: &Device, start: &str) -> Vec<TitleEntry> {
    let titles = device.ask(&AllTitles).unwrap();
    titles
        .into_iter()
        .filter(|entry| entry.title.starts_with(start))
        .collect()
}

pub(super) fn form(device: &Device, id: PageId) -> EditableMeta {
    EditableMeta::of(&device.ask(&GetPage { id }).unwrap().page.meta)
}

fn edit(device: &Device, id: PageId, change: impl FnOnce(&mut EditableMeta)) {
    let base = form(device, id);
    let mut meta = base.clone();
    change(&mut meta);
    device.ask(&SaveMeta { id, meta, base }).unwrap();
}

/// A character of the demo vault whose eyes are blue, then grey from day 14.
pub(super) fn blue_then_grey(device: &Device) -> (PageId, String) {
    let titles = device.ask(&AllTitles).unwrap();
    let who = titles
        .into_iter()
        .find(|entry| entry.kind.as_str() == "character")
        .unwrap();
    edit(device, who.id, |meta| {
        meta.fields.insert(eyes(), text("blue"));
        meta.field_changes.insert(eyes(), vec![from(14, "grey")]);
    });
    (who.id, who.title)
}

#[test]
fn a_sheet_changed_on_two_devices_keeps_both_histories() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let (who, title) = blue_then_grey(&laptop);
    settle(&[&laptop, &phone]);
    assert_eq!(
        form(&phone, who),
        form(&laptop, who),
        "it reaches the phone"
    );
    edit(&laptop, who, |meta| {
        meta.field_changes
            .insert(eyes(), vec![from(14, "grey"), from(20, "white")]);
    });
    edit(&phone, who, |meta| {
        meta.fields.clear();
        meta.field_changes.insert(eyes(), vec![from(3, "blue")]);
    });
    let written = [&laptop, &phone].map(|device| form(device, who).field_changes);
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let kept = named(device, &title);
        assert_eq!(kept.len(), 2, "the page and one copy");
        for history in &written {
            let held = |entry: &TitleEntry| form(device, entry.id).field_changes == *history;
            assert!(kept.iter().any(held), "no history is lost");
        }
    }
}

#[test]
fn a_history_typed_on_a_page_deleted_elsewhere_goes_into_the_rescue_page() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let (who, _) = blue_then_grey(&laptop);
    settle(&[&laptop, &phone]);
    let base = form(&phone, who);
    laptop.ask(&TrashPage { id: who }).unwrap();
    laptop
        .ask(&PurgePage {
            id: who,
            seen: None,
        })
        .unwrap();
    settle(&[&laptop, &phone]);
    let mut meta = base.clone();
    meta.field_changes.insert(eyes(), vec![from(20, "white")]);
    let typed = meta.field_changes.clone();
    let saved = phone
        .ask(&SaveMeta {
            id: who,
            meta,
            base,
        })
        .unwrap();
    assert_eq!(form(&phone, saved.moved_to.unwrap()).field_changes, typed);
}
