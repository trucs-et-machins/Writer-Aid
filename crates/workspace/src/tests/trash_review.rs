//! What the review of WB-76 found: templates in use, pages standing alone, notes, calendars.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::PageRecord;

use super::{DAY, Ws, at, call, call_at, create, fresh, id_of, ok, pid};

fn trash(ws: &mut Ws, id: &Value, days: i64) {
    call_at(ws, "page.trash", json!({"id": id}), at(days * DAY)).unwrap();
}

fn entry(ws: &mut Ws, id: &Value) -> Value {
    let list = ok(ws, "trash.list", Value::Null);
    let found = list.as_array().unwrap().iter().find(|it| it["id"] == *id);
    found.unwrap().clone()
}

fn template(ws: &Ws, kind: &str) -> Value {
    let mut pages = ws.state.pages.values();
    let found = pages.find(|page| {
        let spec = page.meta.template.as_ref();
        spec.is_some_and(|spec| spec.kind.as_str() == kind)
    });
    json!(found.unwrap().id)
}

#[test]
fn the_only_template_of_a_kind_in_use_is_not_deleted() {
    let mut ws = fresh();
    let sheet = template(&ws, "character");
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    trash(&mut ws, &sheet, -1);
    let held = entry(&mut ws, &sheet);
    assert_eq!(held["goes"], "not_yet");
    let args = json!({"id": sheet, "seen": held["seen"]});
    let refused = call(&mut ws, "page.purge", args.clone());
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    let view = ok(&mut ws, "page.get", json!({"id": iris}));
    assert!(!view["template"].is_null(), "Iris keeps the sheet");
    let read = ok(&mut ws, "trash.read", json!({"id": sheet}));
    assert_eq!(read["text"]["fields"][0][0], "Fields");
    trash(&mut ws, &iris, 0);
    assert_eq!(
        entry(&mut ws, &sheet)["goes"],
        "not_yet",
        "Iris may come back"
    );
    ok(&mut ws, "page.purge", json!({"id": iris}));
    assert_eq!(entry(&mut ws, &sheet)["goes"], "itself");
    ok(&mut ws, "page.purge", args);
}

#[test]
fn a_page_standing_on_its_own_stays_when_the_book_goes() {
    let mut ws = fresh();
    let (book, chapter) = (id_of(&ws, "My Book"), id_of(&ws, "Chapter 1"));
    let scene = id_of(&ws, "Scene 1");
    trash(&mut ws, &chapter, -2);
    ok(&mut ws, "trash.restore", json!({"id": scene}));
    trash(&mut ws, &book, 0);
    let kept = ws.state.page(pid(&ws, "Scene 1")).unwrap();
    assert!(kept.meta.trashed.is_none(), "it was not in the book");
}

#[test]
fn notes_are_shown_and_a_new_one_stops_a_deletion() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    create(&mut ws, "character", "Iris", &Value::Null);
    trash(&mut ws, &scene, 0);
    let mut agreed = entry(&mut ws, &scene)["seen"].clone();
    let relation = json!({"id": "0123456789abcdefghjkmnpqrs", "from": pid(&ws, "Iris"),
        "to": scene, "label": "haunts", "back": "haunted by", "note": "Until the end.",
        "created": 0, "updated": 0});
    let relation = serde_json::from_value(relation).unwrap();
    ws.relations()
        .apply(wa_domain::RelationRecord::Live(Box::new(relation)));
    let args = json!({"id": scene, "seen": agreed});
    assert_eq!(call(&mut ws, "page.purge", args), Err(ApiError::Conflict));
    let read = ok(&mut ws, "trash.read", json!({"id": scene}));
    let line = json!(["Iris — haunts — Scene 1", "Until the end."]);
    assert_eq!(read["notes"], json!([line]));
    agreed = read["entry"]["seen"].clone();
    let mut page = ws.state.page(pid(&ws, "Scene 1")).unwrap().clone();
    page.meta.synopsis = "Changed in the same millisecond".to_owned();
    ws.apply_page(PageRecord::Live(Box::new(page)));
    let same_time = json!({"id": scene, "seen": agreed});
    assert_eq!(
        call(&mut ws, "page.purge", same_time),
        Err(ApiError::Conflict)
    );
}

#[test]
fn undo_of_a_restored_calendar_puts_back_its_tags_too() {
    let mut ws = fresh();
    let months = json!([{"name": "Thaw", "days": 30}]);
    let calendar = json!({"months": months, "weekdays": [], "year_format": ""});
    let set =
        json!({"calendar": calendar, "base": {"months": [], "weekdays": [], "year_format": ""}});
    let first = ok(&mut ws, "calendar.set", set.clone())["page"].clone();
    trash(&mut ws, &first, -1);
    assert_eq!(entry(&mut ws, &first)["excerpt"], "Thaw (30 days)");
    ok(&mut ws, "calendar.set", set);
    let restored = ok(&mut ws, "trash.restore", json!({"id": first}));
    assert_eq!(restored["demoted"], json!([first]));
    ok(&mut ws, "trash.undo_restore", json!({"restored": restored}));
    assert_eq!(entry(&mut ws, &first)["conflict"], false);
}
