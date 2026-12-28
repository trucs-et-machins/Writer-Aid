//! Whatever is written, ticked and edited meanwhile: only ticked words change, every changed
//! page has its snapshot, and an undo never touches what was written since (ADR 0039).

use proptest::prelude::*;
use serde_json::{Value, json};

use super::replace::{find, page, run, what};
use super::replace_undo::undo;
use super::{Ws, create, fresh, id_of, write};

fn text() -> impl Strategy<Value = String> {
    let words = vec![
        "Iris",
        "iris",
        "IRIS",
        "d’Iris",
        "Iris’s",
        "[[Iris]]",
        "%%",
        "%",
        "lamp",
        "Jean-Iris",
        "\n",
        "[[@0123456789abcdefghjkmnpqrs|Iris]]",
        "<big>Iris</big>",
        "é",
    ];
    prop::collection::vec(prop::sample::select(words), 0..14).prop_map(|words| words.join(" "))
}

fn scenes(ws: &mut Ws, texts: &[String]) -> Vec<Value> {
    let chapter = id_of(ws, "Chapter 1");
    let titles = ["One", "Two", "Three", "Four"];
    let made = titles.iter().zip(texts).map(|(title, text)| {
        let id = create(ws, "scene", title, &chapter);
        write(ws, &id, text);
        id
    });
    made.collect()
}

/// Every place of the list whose turn in `picks` is yes.
fn some(list: &Value, picks: &[bool]) -> Vec<Value> {
    let mut picks = picks.iter().cycle();
    let pages = list["pages"].as_array().unwrap().iter();
    pages
        .map(|page| {
            let spots = page["spots"].as_array().unwrap().iter();
            let at: Vec<&Value> = spots
                .filter(|_| picks.next() == Some(&true))
                .map(|spot| &spot["at"])
                .collect();
            json!({"id": page["page"]["id"], "seen": page["seen"], "spots": at})
        })
        .filter(|page| page["spots"] != json!([]))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]
    #[test]
    fn nothing_is_lost(
        texts in prop::collection::vec(text(), 4),
        picks in prop::collection::vec(any::<bool>(), 1..9),
        typed in prop::collection::vec(prop::option::of(text()), 4),
        later in prop::collection::vec(prop::option::of(text()), 4),
        with in prop::sample::select(vec!["Maeve", "", "%", "Élise Vane"]),
    ) {
        let mut ws = fresh();
        let ids = scenes(&mut ws, &texts);
        let what = what("Iris", with);
        let pages = some(&find(&mut ws, &what), &picks);
        for (id, new) in ids.iter().zip(&typed) {
            if let Some(new) = new {
                write(&mut ws, id, new);
            }
        }
        let before: Vec<String> = ids.iter().map(|id| page(&ws, id).body).collect();
        let done = run(&mut ws, &what, &pages);
        for (at, id) in ids.iter().enumerate() {
            let (now, old) = (page(&ws, id).body, &before[at]);
            let edited = *old != texts[at];
            prop_assert!(!edited || now == *old, "a page typed on since was changed");
            let kept = ws.state.snapshots.values().any(|it| it.body == *old);
            prop_assert!(now == *old || kept, "changed without a snapshot");
        }
        let mut expected = before.clone();
        for (at, id) in ids.iter().enumerate() {
            if let Some(new) = &later[at] && page(&ws, id).body != *new {
                write(&mut ws, id, new);
                expected[at].clone_from(new);
            }
        }
        if done["undo"].is_null() {
            return Ok(());
        }
        undo(&mut ws, &done).unwrap();
        let after: Vec<String> = ids.iter().map(|id| page(&ws, id).body).collect();
        prop_assert_eq!(after, expected);
    }
}
