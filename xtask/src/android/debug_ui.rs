//! The config merged into the debug Android build: Trunk builds the UI with the `ui-debug` profile.

/// Config merged into the debug build only: Trunk builds the UI with the `ui-debug` cargo
/// profile (release-like, without LTO) instead of `release`. The release commands never read it.
pub(super) fn config() -> String {
    serde_json::json!({
        "build": {
            "beforeBuildCommand": {
                "script": "trunk build --release --cargo-profile ui-debug --skip-version-check",
                "cwd": "../ui"
            }
        }
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::config;

    #[test]
    fn debug_ui_build_uses_the_ui_debug_profile() {
        let text = config();
        assert!(text.contains("--cargo-profile ui-debug"), "{text}");
        assert!(!text.contains("--cargo-profile release"), "{text}");
        assert!(text.contains("\"cwd\":\"../ui\""), "{text}");
    }
}
