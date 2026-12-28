//! WB-08: every input connection of the Android WebView asks the keyboard not to learn.

use std::fs;
use std::path::Path;

/// A text file from the repository root.
fn repo(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(file).expect("readable")
}

/// Wry pastes `WRY_RUSTWEBVIEW_CLASS_EXTENSION` into `RustWebView`; without it the flag is lost.
#[test]
fn the_webview_hands_each_input_connection_to_keyboard_privacy() {
    let config = repo(".cargo/config.toml");
    assert!(
        config.contains("WRY_RUSTWEBVIEW_CLASS_EXTENSION"),
        "the env entry"
    );
    assert!(
        config.contains("override fun onCreateInputConnection"),
        "the override"
    );
    assert!(
        config.contains("KeyboardPrivacy.apply(context, outAttrs)"),
        "the call"
    );
}

/// `KeyboardPrivacy.kt` reads the key the Rust side writes, and adds the no-learning flag.
#[test]
fn keyboard_privacy_reads_the_setting_rust_writes() {
    let kotlin =
        repo("crates/app/gen/android/app/src/main/java/dev/writeraid/app/KeyboardPrivacy.kt");
    let settings = wa_api::Settings {
        keyboard_learning: wa_api::KeyboardLearning::Allowed,
        ..wa_api::Settings::default()
    };
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("\"keyboard_learning\":\"allowed\""), "{json}");
    assert!(kotlin.contains("KEY = \"keyboard_learning\""), "same key");
    assert!(
        kotlin.contains("optString(KEY) != \"allowed\""),
        "same value"
    );
    assert!(
        kotlin.contains("IME_FLAG_NO_PERSONALIZED_LEARNING"),
        "the flag"
    );
}

/// Settings names the keyboard in use: the plugin's keys match the reply, and the manifest lets
/// the app see keyboards at all (Android 11 hides other apps otherwise).
#[test]
fn the_keyboard_plugin_answers_what_rust_reads() {
    let kotlin =
        repo("crates/app/gen/android/app/src/main/java/dev/writeraid/app/KeyboardPlugin.kt");
    let reply = serde_json::to_value(wa_api::Keyboard {
        name: "Example".to_owned(),
        built_in: false,
    })
    .unwrap();
    for key in reply.as_object().unwrap().keys() {
        assert!(kotlin.contains(&format!("put(\"{key}\"")), "{key}");
    }
    let manifest = repo("crates/app/gen/android/app/src/main/AndroidManifest.xml");
    assert!(manifest.contains("android.view.InputMethod"), "visible");
}
