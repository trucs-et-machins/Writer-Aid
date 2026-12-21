//! WA-F6: the Tauri API is not a page global, and the UI cannot widen what it may call.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The global that `withGlobalTauri` would add, spelled so this file does not contain it.
const GLOBAL: &str = concat!("__TAURI", "__");

/// What the UI may ask of the app, exactly (`capabilities/default.json`).
const ALLOWED: [&str; 5] = [
    "core:event:allow-listen",
    "allow-call",
    "core:app:allow-register-listener",
    "core:app:allow-remove-listener",
    "core:app:allow-exit",
];

/// A path from the repository root.
fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// A JSON file from the repository.
fn json(path: &str) -> Value {
    let text = fs::read_to_string(repo(path)).expect("readable");
    serde_json::from_str(&text).expect("JSON")
}

/// Every file under `dir`, recursively.
fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("readable folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[test]
fn the_tauri_api_is_not_a_global() {
    let config = json("crates/app/tauri.conf.json");
    assert_eq!(config["app"]["withGlobalTauri"], Value::Bool(false));
}

#[test]
fn no_ui_source_uses_the_global() {
    let mut found = vec![repo("crates/ui/index.html"), repo("editor/demo.html")];
    files(&repo("crates/ui/src"), &mut found);
    files(&repo("editor/src"), &mut found);
    for path in found {
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert!(!text.contains(GLOBAL), "{} uses {GLOBAL}", path.display());
    }
}

#[test]
fn the_ui_capability_is_no_wider() {
    let capability = json("crates/app/capabilities/default.json");
    let granted: Vec<&str> = capability["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(granted, ALLOWED);
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
}
