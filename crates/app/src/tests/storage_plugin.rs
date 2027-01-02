//! WB-12: the manifest asks for no more than it should, and `StoragePlugin.kt` and
//! `shell/storage.rs` agree on names.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use wa_api::StorageAccess;

/// A text file of this crate.
fn source(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    fs::read_to_string(file).expect("readable")
}

/// The Kotlin plugin.
fn plugin() -> String {
    source("gen/android/app/src/main/java/dev/writeraid/app/StoragePlugin.kt")
}

#[test]
fn the_manifest_asks_for_the_network_and_all_files_access_only() {
    let manifest = source("gen/android/app/src/main/AndroidManifest.xml");
    let asked: BTreeSet<&str> = manifest
        .split("<uses-permission")
        .skip(1)
        .filter_map(|tag| tag.split("android:name=\"").nth(1)?.split('"').next())
        .collect();
    let expected = BTreeSet::from([
        "android.permission.INTERNET",
        "android.permission.MANAGE_EXTERNAL_STORAGE",
    ]);
    assert_eq!(asked, expected);
    assert!(!manifest.contains("requestLegacyExternalStorage"), "legacy");
}

#[test]
fn rust_registers_the_plugin_and_commands_kotlin_has() {
    let kotlin = plugin();
    let rust = source("src/shell/storage.rs");
    assert!(kotlin.contains("class StoragePlugin("), "the class");
    assert!(rust.contains("\"StoragePlugin\""), "registered");
    assert!(rust.contains("new(\"storage\")"), "the plugin name");
    for command in ["status", "ask"] {
        let declared = format!("@Command\n  fun {command}(invoke: Invoke)");
        assert!(kotlin.contains(&declared), "{command} in Kotlin");
        let ran = format!("(\"{command}\", ())");
        assert!(rust.contains(&ran), "{command} from Rust");
    }
}

#[test]
fn kotlin_answers_with_the_words_and_keys_rust_reads() {
    let kotlin = plugin();
    for access in [StorageAccess::TooOld, StorageAccess::Off, StorageAccess::On] {
        let word = serde_json::to_string(&access).unwrap();
        let put = format!("put(\"access\", {word})");
        assert!(kotlin.contains(&put), "{put}");
    }
    for key in ["volumes", "access", "path", "name", "removable"] {
        assert!(kotlin.contains(&format!("put(\"{key}\"")), "{key}");
    }
}
