//! Notices of the installers' parts that are not Rust crates: the Windows installer
//! (`WebView2` loader, NSIS, `WiX`), Jackson (used by Tauri) and the Android app's libraries.

use crate::licenses_text::Component;

const WEBVIEW2_LICENSE: &str = include_str!("../licenses/installer/webview2-LICENSE.txt");
const WEBVIEW2_NOTICE: &str = include_str!("../licenses/installer/webview2-NOTICE.txt");
const NSIS_UTILS: &str = include_str!("../licenses/installer/nsis_tauri_utils-LICENSE_MIT.txt");
const NSIS_LZMA: &str = include_str!("../licenses/installer/nsis-lzma-source.txt");
const NSIS_CPL: &str = include_str!("../licenses/installer/nsis-CPL-1.0.txt");
const JACKSON_DATABIND: &str = include_str!("../licenses/installer/jackson-databind-NOTICE.txt");
const JACKSON_CORE: &str = include_str!("../licenses/installer/jackson-core-NOTICE.txt");
const FAST_DOUBLE_LICENSE: &str =
    include_str!("../licenses/installer/jackson-core-FastDoubleParser-LICENSE.txt");
const FAST_DOUBLE_NOTICE: &str =
    include_str!("../licenses/installer/jackson-core-FastDoubleParser-NOTICE.txt");
const BIGINT_LICENSE: &str = include_str!("../licenses/installer/jackson-core-bigint-LICENSE.txt");
const ANDROID: &str = include_str!("../licenses/installer/android-libraries.txt");
const APACHE_2: &str = include_str!("../licenses/installer/apache-2.0.txt");
const WIX_LICENSE: &str = include_str!("../licenses/installer/wix-3.14.1-LICENSE.txt");
const WIX_SOURCE: &str = include_str!("../licenses/installer/wix-3.14.1-source.txt");

/// The notices of the installers' own parts, one component each.
pub(crate) fn components() -> Vec<Component> {
    vec![
        part(
            "WebView2 loader (Microsoft WebView2 1.0.3650.58)",
            &[WEBVIEW2_LICENSE, WEBVIEW2_NOTICE],
        ),
        part("nsis_tauri_utils 0.5.3", &[NSIS_UTILS]),
        part(
            "NSIS LZMA compression module (source)",
            &[NSIS_LZMA, NSIS_CPL],
        ),
        part(
            "Jackson NOTICE (jackson-databind 2.15.3)",
            &[JACKSON_DATABIND],
        ),
        part(
            "Jackson NOTICE (jackson-core 2.15.3)",
            &[
                JACKSON_CORE,
                FAST_DOUBLE_LICENSE,
                FAST_DOUBLE_NOTICE,
                BIGINT_LICENSE,
            ],
        ),
        part(
            "AndroidX, Material and Kotlin libraries (Android)",
            &[ANDROID, APACHE_2],
        ),
        part(
            "WiX Toolset 3.14.1 (helper and dialogs in the Windows msi)",
            &[WIX_LICENSE, WIX_SOURCE],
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
    fn every_part_has_its_texts() {
        let parts = components();
        assert_eq!(parts.len(), 7, "seven parts");
        for part in &parts {
            assert!(!part.texts.is_empty(), "{}", part.label);
            for text in &part.texts {
                assert!(!text.trim().is_empty(), "{}", part.label);
                assert!(!text.contains("/home/"), "{}", part.label);
            }
        }
    }
}
