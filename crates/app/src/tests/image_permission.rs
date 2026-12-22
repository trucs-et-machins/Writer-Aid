//! The webview gets no file permission: the capability file grants none (ADR 0028).

use std::fs;
use std::path::Path;

#[test]
fn the_webview_is_granted_no_file_permission() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    let mut checked = 0;
    for entry in fs::read_dir(dir).expect("capabilities folder") {
        let path = entry.expect("entry").path();
        let text = fs::read_to_string(&path).expect("readable");
        let capability: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        for permission in capability["permissions"].as_array().into_iter().flatten() {
            let name = permission.as_str().unwrap_or_default();
            assert!(
                !name.contains("fs:") && !name.contains("fs-"),
                "{name} is granted"
            );
        }
        checked += 1;
    }
    assert!(checked >= 1, "at least the UI capability was read");
}
