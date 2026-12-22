//! The guard of the backup text: a page with a story date, a calendar and unknown keys, a plain
//! page and a mark are written exactly as before maps existed. The literal is the text of the
//! base commit 4ef6024 (before this branch), not of this code.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::export::{BackupOptions, ExportScope, export_backup_marked};
use crate::{Mark, Page, PageId, Timestamp};

/// A page as JSON: `meta` holds the fields the page has.
fn page(id: &str, meta: &Value, body: &str) -> Page {
    let json = json!({
        "id": id,
        "meta": meta,
        "body": body,
    });
    serde_json::from_value(json).unwrap()
}

/// The pages: one with a story date, a calendar, a map and unknown keys; one plain.
fn pages() -> BTreeMap<PageId, Page> {
    let dated = page(
        "00000000000000000000000001",
        &json!({
            "kind": "scene",
            "title": "Dated \"scene\" / one",
            "parent": null,
            "rank": "a2",
            "status": null,
            "synopsis": "",
            "tags": [],
            "aliases": [],
            "fields": {},
            "template": null,
            "created": 1_795_687_200_000_i64,
            "updated": 1_795_687_200_000_i64,
            "trashed": null,
            "story_date": {"start": {"day": 3, "time": ""}},
            "calendar": {"months": [{"name": "Frost", "days": 30}],
                "weekdays": ["Sun"], "first_year": 1200, "year_format": ""},
            "hue": "red",
        }),
        "Body.\n",
    );
    let plain = page(
        "00000000000000000000000002",
        &json!({
            "kind": "note",
            "title": "Plain",
            "parent": null,
            "rank": "a1",
            "status": null,
            "synopsis": "",
            "tags": [],
            "aliases": [],
            "fields": {},
            "template": null,
            "created": 1_795_687_200_000_i64,
            "updated": 1_795_687_200_000_i64,
            "trashed": null,
        }),
        "Plain body.\n",
    );
    [dated, plain]
        .into_iter()
        .map(|page| (page.id, page))
        .collect()
}

/// One open mark on the dated page.
fn mark() -> Mark {
    serde_json::from_value(json!({
        "id": "00000000000000000000000003",
        "page": "00000000000000000000000001",
        "kind": "fix",
        "note": "Check the date.",
        "anchor": {"quote": "Body.", "prefix": "", "suffix": "", "offset": 0},
        "created": 1_795_687_200_000_i64,
        "updated": 1_795_687_200_000_i64,
    }))
    .unwrap()
}

/// The whole backup as one text: each file under its path.
fn text_of(files: &[crate::export::ExportFile]) -> String {
    let mut text = String::new();
    for file in files {
        write!(text, "== {}\n{}", file.path, file.content).unwrap();
    }
    text
}

#[test]
fn a_backup_with_story_date_calendar_map_unknown_keys_and_marks_is_as_before() {
    let pages = pages();
    let mark = mark();
    let scope = ExportScope::Vault;
    let options = BackupOptions {
        scope: &scope,
        app_version: "0.6.1",
        now: Timestamp::from_millis(1_795_687_200_000),
    };
    let files = export_backup_marked(&pages, &BTreeMap::new(), &[&mark], options);
    assert_eq!(text_of(&files), EXPECTED);
}

const EXPECTED: &str = r#"== Manuscript/01 Dated scene one.md
---
title: "Dated \"scene\" / one"
kind: "scene"
id: "00000000000000000000000001"
rank: "a2"
created: "2026-11-26T10:00:00.000Z"
updated: "2026-11-26T10:00:00.000Z"
writer-aid: {"meta":{"calendar":{"first_year":1200,"months":[{"days":30,"name":"Frost"}],"weekdays":["Sun"],"year_format":""},"hue":"red","story_date":{"start":{"day":3}}}}
---
Body.
== note/Plain.md
---
title: "Plain"
kind: "note"
id: "00000000000000000000000002"
rank: "a1"
created: "2026-11-26T10:00:00.000Z"
updated: "2026-11-26T10:00:00.000Z"
---
Plain body.
== writer-aid-export.json
{
  "writer-aid-export": 1,
  "app_version": "0.6.1",
  "exported": "2026-11-26T10:00:00.000Z",
  "scope": {
    "type": "vault"
  },
  "pages": 2,
  "snapshots": 0,
  "marks": 1,
  "note": "Plain-text backup written by Writer Aid. These files are NOT encrypted: anyone who can open this folder can read them. Import it back from the app."
}
== writer-aid-marks.json
{
  "marks": [
    {
      "id": "00000000000000000000000003",
      "page": "00000000000000000000000001",
      "kind": "fix",
      "note": "Check the date.",
      "anchor": {
        "quote": "Body.",
        "prefix": "",
        "suffix": "",
        "offset": 0
      },
      "created": "2026-11-26T10:00:00.000Z",
      "updated": "2026-11-26T10:00:00.000Z"
    }
  ]
}
"#;
