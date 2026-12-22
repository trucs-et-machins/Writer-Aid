use proptest::prelude::*;
use serde_json::{Value, json};

use super::BlobFile::{Absent, Damaged, Present};
use super::{
    AttachmentError, AttachmentRecord, NAME_MAX, PictureState, SIDE_MAX, STORED_MAX, picture_state,
};
use crate::ids::Id;
use crate::time::Timestamp;

const ID: &str = "1pj6se48sc43j6kvzvt5g08jrt";
const SHA: &str = "ab00000000000000000000000000000000000000000000000000000000000001";

fn live_json() -> Value {
    json!({"state": "live", "id": ID, "name": "Map", "mime": "image/png",
        "width": 640, "height": 480, "bytes": 1234, "sha256": SHA, "created": 5,
        "later": {"kept": true}})
}

fn live_of(plain: &Value) -> AttachmentRecord {
    AttachmentRecord::read(plain.to_string().as_bytes()).expect("a live record")
}

#[test]
fn a_live_record_reads_its_fields_and_keeps_unknown_keys() {
    let record = live_of(&live_json());
    let AttachmentRecord::Live(live) = &record else {
        panic!("a live record");
    };
    assert_eq!(live.name.as_deref(), Some("Map"));
    assert_eq!((live.width, live.height), (640, 480));
    assert_eq!(live.bytes, 1234);
    assert!(live.extra.contains_key("later"), "unknown key kept");
    assert_eq!(live.check(), Ok(()));
}

#[test]
fn a_live_record_writes_back_the_same_object() {
    let plain = live_json();
    let written = live_of(&plain).write().unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&written).unwrap(), plain);
}

#[test]
fn a_gone_marker_reads_and_writes_back() {
    let plain = json!({"state": "gone", "id": ID, "deleted": 9, "later": 1});
    let record = AttachmentRecord::read(plain.to_string().as_bytes()).unwrap();
    assert!(record.is_gone());
    assert_eq!(record.name(), None);
    assert_eq!(
        serde_json::from_slice::<Value>(&record.write().unwrap()).unwrap(),
        plain
    );
}

#[test]
fn a_state_this_version_does_not_know_is_kept_as_read() {
    let plain = json!({"state": "archived", "id": ID, "name": "Old", "extra": [1, 2]});
    let record = AttachmentRecord::read(plain.to_string().as_bytes()).unwrap();
    assert!(matches!(record, AttachmentRecord::Other(_)));
    assert_eq!(record.name(), Some("Old"), "the name is still shown");
    assert!(!record.is_gone());
    assert_eq!(
        serde_json::from_slice::<Value>(&record.write().unwrap()).unwrap(),
        plain,
        "written back exactly"
    );
}

#[test]
fn a_record_without_a_state_or_not_an_object_is_refused() {
    for bytes in [&b"[]"[..], b"7", br#"{"id":"x"}"#, b"junk", b""] {
        assert_eq!(
            AttachmentRecord::read(bytes),
            Err(AttachmentError::NotARecord),
            "{bytes:?}"
        );
    }
}

#[test]
fn minimal_older_records_still_read_by_their_state() {
    let gone = AttachmentRecord::read(br#"{"state":"gone","id":"x"}"#).unwrap();
    assert!(gone.is_gone());
    let live = AttachmentRecord::read(br#"{"state":"live","name":"Map"}"#).unwrap();
    assert_eq!(live.name(), Some("Map"));
    let odd = AttachmentRecord::read(br#"{"state":"later"}"#).unwrap();
    assert!(matches!(odd, AttachmentRecord::Other(_)));
}

#[test]
fn a_known_state_with_fields_that_do_not_read_is_refused() {
    let bad = br#"{"state":"live","width":"wide"}"#;
    assert_eq!(AttachmentRecord::read(bad), Err(AttachmentError::Fields));
}

#[test]
fn the_name_is_limited_to_255_characters() {
    let AttachmentRecord::Live(mut live) = live_of(&live_json()) else {
        panic!("a live record");
    };
    live.name = Some("n".repeat(NAME_MAX));
    assert_eq!(live.check(), Ok(()));
    live.name = Some("n".repeat(NAME_MAX + 1));
    assert!(live.check().is_err(), "one over");
    live.name = Some(String::new());
    assert!(live.check().is_err(), "empty");
}

#[test]
fn sides_bytes_format_and_checksum_have_their_limits() {
    let AttachmentRecord::Live(base) = live_of(&live_json()) else {
        panic!("a live record");
    };
    let base: super::Attachment = *base;
    let mut at = base.clone();
    at.width = SIDE_MAX;
    at.height = SIDE_MAX;
    at.bytes = STORED_MAX;
    assert_eq!(at.check(), Ok(()), "exactly at each limit");
    for broken in [
        |it: &mut super::Attachment| it.width = SIDE_MAX + 1,
        |it: &mut super::Attachment| it.height = 0,
        |it: &mut super::Attachment| it.bytes = STORED_MAX + 1,
        |it: &mut super::Attachment| it.bytes = 0,
        |it: &mut super::Attachment| it.mime = "image/webp".to_owned(),
        |it: &mut super::Attachment| it.sha256 = "AB".repeat(32),
        |it: &mut super::Attachment| it.id = None,
    ] {
        let mut bad = base.clone();
        broken(&mut bad);
        assert!(bad.check().is_err());
    }
}

#[test]
fn the_picture_state_is_one_pure_table() {
    let live = live_of(&live_json());
    let gone = AttachmentRecord::read(br#"{"state":"gone","id":"x"}"#).unwrap();
    let other = AttachmentRecord::read(br#"{"state":"later"}"#).unwrap();
    let cases = [
        (Some(&live), Absent, PictureState::NotYet),
        (Some(&live), Present, PictureState::Here),
        (Some(&live), Damaged, PictureState::Damaged),
        (Some(&gone), Absent, PictureState::Removed),
        (Some(&gone), Present, PictureState::Removed),
        (Some(&gone), Damaged, PictureState::Removed),
        (Some(&other), Present, PictureState::NotYet),
        (None, Present, PictureState::NotYet),
        (None, Absent, PictureState::NotYet),
    ];
    for (record, blob, want) in cases {
        assert_eq!(picture_state(record, blob), want, "{blob:?}");
    }
}

#[test]
fn a_hostile_record_never_panics() {
    let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
    let samples: [&[u8]; 6] = [
        deep.as_bytes(),
        b"{\"state\":\"live\",\"width\":1e999}",
        b"{\"state\":\"gone\",\"deleted\":\"x\"}",
        b"{\"state\":\"live\",\"id\":\"\xff\xfe\"}",
        br#"{"state":null}"#,
        br#"{"state":"live","name":"n","created":-9223372036854775808}"#,
    ];
    for bytes in samples {
        let _ignored = AttachmentRecord::read(bytes).map(|record| record.write());
    }
}

proptest! {
    #[test]
    fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ignored = AttachmentRecord::read(&bytes);
    }

    #[test]
    fn a_read_record_writes_back_what_it_read(
        raw in any::<[u8; 16]>(),
        name in "[ -~]{0,40}",
        width in 0_u32..=SIDE_MAX,
        bytes in 0_u64..=STORED_MAX,
        millis in any::<i64>(),
    ) {
        let plain = json!({"state": "live", "id": Id::<()>::from_bytes(raw).to_string(),
            "name": name, "mime": "image/jpeg", "width": width, "height": 1,
            "bytes": bytes, "sha256": SHA, "created": millis, "kept": [1, "two"]});
        let record = AttachmentRecord::read(plain.to_string().as_bytes()).unwrap();
        let written: Value = serde_json::from_slice(&record.write().unwrap()).unwrap();
        prop_assert_eq!(written, plain);
        prop_assert!(matches!(&record, AttachmentRecord::Live(live)
            if live.created == Timestamp::from_millis(millis)));
    }
}

#[test]
fn a_gone_marker_is_gone_whatever_its_other_fields_are() {
    for plain in [
        &br#"{"state":"gone","deleted":"x"}"#[..],
        br#"{"state":"gone","id":"x","deleted":true,"later":1}"#,
    ] {
        let record = AttachmentRecord::read(plain).unwrap();
        assert!(record.is_gone(), "{plain:?}");
    }
}

#[test]
fn a_live_record_with_a_bad_field_is_unreadable_but_keeps_its_name() {
    let plain = br#"{"state":"live","width":"x","name":"n"}"#;
    assert_eq!(AttachmentRecord::read(plain), Err(AttachmentError::Fields));
    assert_eq!(super::read_name(plain), Some("n".to_owned()));
    assert_eq!(super::read_name(b"[1]"), None);
}

#[test]
fn debug_output_shows_no_name_and_no_unknown_content() {
    let mut picture = picture_of_test();
    picture
        .extra
        .insert("secret".to_owned(), json!("hidden text"));
    let shown = format!("{picture:?}");
    assert!(!shown.contains("Secret Title"), "{shown}");
    assert!(!shown.contains("hidden text"), "{shown}");
    let other = AttachmentRecord::read(br#"{"state":"later","name":"Old Name","x":"y"}"#).unwrap();
    let other_shown = format!("{other:?}");
    assert!(!other_shown.contains("Old Name"), "{other_shown}");
}

fn picture_of_test() -> super::Attachment {
    let AttachmentRecord::Live(live) = live_of(&json!({"state": "live", "id": ID,
        "name": "Secret Title", "mime": "image/png", "width": 1, "height": 1, "bytes": 1,
        "sha256": SHA, "created": 1}))
    else {
        panic!("a live record");
    };
    *live
}

#[test]
fn a_gone_marker_writes_back_the_malformed_fields_it_read() {
    let plain = br#"{"state":"gone","deleted":"x","id":"not-an-id","later":1}"#;
    let record = AttachmentRecord::read(plain).unwrap();
    let written: Value = serde_json::from_slice(&record.write().unwrap()).unwrap();
    assert_eq!(written["state"], "gone");
    assert_eq!(written["deleted"], "x");
    assert_eq!(written["id"], "not-an-id");
    assert_eq!(written["later"], 1);
}
