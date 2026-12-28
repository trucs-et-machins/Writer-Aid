//! Limits, exactly: the longest title of a capture, the longest dictionary word and the most
//! words kept.

use core::fmt::Write as _;

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::builtin;

use crate::calls::dictionary::MAX_WORDS;
use crate::tests::{call, fresh, ok};

#[test]
fn a_capture_title_keeps_60_characters_whole_and_never_grows_past_them() {
    for (length, expected) in [
        (60, "é".repeat(60)),
        (61, format!("{}…", "é".repeat(59))),
        (200, format!("{}…", "é".repeat(59))),
    ] {
        let mut ws = fresh();
        let text = "é".repeat(length);
        ok(&mut ws, "inbox.capture", json!({"text": text}));
        let inbox = ok(&mut ws, "inbox.list", Value::Null);
        assert_eq!(inbox[0]["title"], expected, "{length} characters");
    }
}

#[test]
fn a_dictionary_word_may_have_64_characters_and_no_more() {
    let mut ws = fresh();
    let longest = "é".repeat(64);
    let added = ok(&mut ws, "dictionary.add", json!({"word": longest}));
    assert_eq!(added, json!([longest]));
    let longer = call(&mut ws, "dictionary.add", json!({"word": "é".repeat(65)}));
    assert!(matches!(longer, Err(ApiError::Invalid(_))), "{longer:?}");
}

#[test]
fn a_dictionary_takes_its_last_word_then_refuses_another_and_keeps_all() {
    let mut ws = fresh();
    ok(&mut ws, "dictionary.add", json!({"word": "w1"}));
    let mut pages = ws.state.pages.values_mut();
    let page = pages.find(|page| page.meta.kind.as_str() == builtin::DICTIONARY);
    let body = &mut page.unwrap().body;
    for n in 2..MAX_WORDS {
        write!(body, "\nw{n}\t1").unwrap();
    }
    let count = |words: &Value| words.as_array().map(Vec::len);
    let last = ok(&mut ws, "dictionary.add", json!({"word": "last"}));
    assert_eq!(count(&last), Some(MAX_WORDS), "the last place");
    let over = call(&mut ws, "dictionary.add", json!({"word": "over"}));
    assert!(matches!(over, Err(ApiError::Invalid(_))), "{over:?}");
    assert_eq!(ok(&mut ws, "dictionary.get", json!(null)), last, "all kept");
}
