//! The guard: a vault without maps is backed up exactly as before maps existed. Pins are
//! digests of the backup text with the random ids replaced by numbered placeholders.

use std::fmt::Write as _;

use serde_json::{Value, json};
use wa_domain::Page;

use super::{Ws, create, fresh, id_of, ok, set_meta, write};

/// FNV-1a over the bytes: a digest that is the same on every run and every branch.
fn digest(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01B3)
    });
    format!("{hash:016x}")
}

/// Every id of a page or snapshot, as text.
fn ids(ws: &Ws) -> Vec<String> {
    let pages = ws
        .state
        .pages
        .values()
        .map(|page: &Page| page.id.to_string());
    let snapshots = ws.state.snapshots.values().map(|snap| snap.id.to_string());
    pages.chain(snapshots).collect()
}

/// The version of the app that the pinned digests were taken with.
const PINNED_VERSION: &str = "0.6.1";

/// The backup as one text, each random id replaced by `<idN>`, numbered by first appearance,
/// and this build's version by the one of the pins, so that a release does not change them.
fn normalised(ws: &Ws, files: &Value) -> String {
    let known = ids(ws);
    let mut rest = String::new();
    for file in files.as_array().unwrap() {
        write!(rest, "== {}\n{}\n", file[0], file[1]).unwrap();
    }
    let version = |of: &str| format!(r#"\"app_version\": \"{of}\""#);
    let mine = version(env!("CARGO_PKG_VERSION"));
    assert_eq!(rest.matches(&mine).count(), 1, "one version");
    rest = rest.replace(&mine, &version(PINNED_VERSION));
    let mut seen: Vec<String> = Vec::new();
    let mut out = String::new();
    while let Some((at, id)) = known
        .iter()
        .filter_map(|id| rest.find(id.as_str()).map(|at| (at, id)))
        .min_by_key(|(at, _)| *at)
    {
        out.push_str(rest.get(..at).unwrap_or_default());
        let number = seen.iter().position(|old| old == id).unwrap_or_else(|| {
            seen.push(id.clone());
            seen.len() - 1
        });
        write!(out, "<id{number}>").unwrap();
        rest = rest.get(at + id.len()..).unwrap_or_default().to_owned();
    }
    out.push_str(&rest);
    out
}

/// A vault with odd titles, links, a trashed page and a snapshot; no maps.
fn odd_vault() -> Ws {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    let odd = create(&mut ws, "note", "Odd \"title\" & 'more' / 2", &book);
    write(
        &mut ws,
        &odd,
        "See [[Scene 1]] and [[Chapter 1|the first]] and a #tag.\n",
    );
    set_meta(
        &mut ws,
        &odd,
        "Odd \"title\" & 'more' / 2",
        &["alias one"],
        &json!({}),
    );
    let gone = create(&mut ws, "note", "Gone", &book);
    ok(&mut ws, "page.trash", json!({ "id": gone }));
    let scene = id_of(&ws, "Scene 1");
    ok(
        &mut ws,
        "snapshot.take",
        json!({ "id": scene, "label": "Draft 1" }),
    );
    ws
}

#[test]
fn a_vault_without_maps_is_backed_up_as_before() {
    let mut ws = odd_vault();
    let whole = ok(
        &mut ws,
        "export.backup",
        json!({ "scope": {"type": "vault"} }),
    )["files"]
        .clone();
    let book = id_of(&ws, "My Book");
    let part = ok(
        &mut ws,
        "export.backup",
        json!({ "scope": {"type": "subtree", "root": book} }),
    )["files"]
        .clone();
    let pins = [
        digest(normalised(&ws, &whole).as_bytes()),
        digest(normalised(&ws, &part).as_bytes()),
    ];
    assert_eq!(
        pins,
        ["5ccde88b6decdbde", "139f156aab864114"],
        "the backup of a vault without maps is as before"
    );
}
