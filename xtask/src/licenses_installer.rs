//! Notices of the installers' parts that are not Rust crates: the Windows installer
//! (`WebView2` loader, NSIS), Jackson (used by Tauri) and the Android app's libraries.

use crate::licenses_text::Component;

const WEBVIEW2: &str = include_str!("../licenses/installer/webview2-LICENSE.txt");
const NSIS_UTILS: &str = include_str!("../licenses/installer/nsis_tauri_utils-LICENSE_MIT.txt");
const NSIS_LZMA: &str = include_str!("../licenses/installer/nsis-lzma-source.txt");
const JACKSON_DATABIND: &str = include_str!("../licenses/installer/jackson-databind-NOTICE.txt");
const JACKSON_CORE: &str = include_str!("../licenses/installer/jackson-core-NOTICE.txt");
const ANDROID: &str = include_str!("../licenses/installer/android-libraries.txt");
const APACHE_2: &str = include_str!("../licenses/installer/apache-2.0.txt");

/// The notices of the installers' own parts, one component each.
pub(crate) fn components() -> Vec<Component> {
    vec![
        part("WebView2 loader (Microsoft)", &[WEBVIEW2]),
        part("nsis_tauri_utils 0.5.3", &[NSIS_UTILS]),
        part("NSIS LZMA compression module (source)", &[NSIS_LZMA]),
        part(
            "Jackson NOTICE (jackson-databind 2.15.3)",
            &[JACKSON_DATABIND],
        ),
        part("Jackson NOTICE (jackson-core 2.15.3)", &[JACKSON_CORE]),
        part(
            "AndroidX, Material and Kotlin libraries (Android)",
            &[ANDROID, APACHE_2],
        ),
    ]
}

/// A component with the given label and texts.
fn part(label: &str, texts: &[&str]) -> Component {
    Component {
        label: label.to_owned(),
        texts: texts.iter().map(|text| (*text).to_owned()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::components;

    #[test]
    fn every_part_has_its_text() {
        let parts = components();
        assert_eq!(parts.len(), 6, "six parts");
        assert!(
            parts[0].texts[0].contains("Microsoft Corporation"),
            "WebView2 text"
        );
        assert!(parts[5].texts[1].contains("Apache License"), "Apache text");
        for part in &parts {
            for text in &part.texts {
                assert!(!text.trim().is_empty(), "{}", part.label);
                assert!(!text.contains("/home/"), "{}", part.label);
            }
        }
    }
}
