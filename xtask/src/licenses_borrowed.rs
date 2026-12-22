//! Notices of code that a shipped crate borrowed from another project without that
//! project's notice. Each entry names the one crate version that contains the code.

use crate::licenses_text::Component;

const LIBWEBP: &str = include_str!("../licenses/borrowed/libwebp-COPYING.txt");
const RFC_6386: &str = include_str!("../licenses/borrowed/rfc6386-section-20.26.txt");
const CHROMIUM: &str = include_str!("../licenses/borrowed/chromium-LICENSE.txt");
const STB_MIT: &str = include_str!("../licenses/borrowed/stb-MIT.txt");
const IJG: &str = include_str!("../licenses/borrowed/ijg-LEGAL-ISSUES.txt");
const OXIPNG: &str = include_str!("../licenses/borrowed/oxipng-LICENSE.txt");
const JDCOLEXT: &str = include_str!("../licenses/borrowed/libjpeg-turbo-jdcolext-header.txt");

/// Borrowed code in one crate version: its origin and the notices of that origin.
pub(crate) struct Borrowed {
    /// Crate name, as in `Cargo.lock`.
    pub name: &'static str,
    /// The exact version that contains the borrowed code.
    pub version: &'static str,
    /// Where the code comes from, for the notice.
    pub origin: &'static str,
    /// The origin's notices, one text per file.
    pub texts: &'static [&'static str],
}

/// The listed crates. A listed crate that is not shipped is skipped.
pub(crate) const LISTED: &[Borrowed] = &[
    Borrowed {
        name: "image-webp",
        version: "0.2.5",
        origin: "libwebp and RFC 6386",
        texts: &[LIBWEBP, RFC_6386],
    },
    Borrowed {
        name: "simd-adler32",
        version: "0.3.10",
        origin: "Chromium",
        texts: &[CHROMIUM],
    },
    Borrowed {
        name: "jpeg-decoder",
        version: "0.3.2",
        origin: "stb and the Independent JPEG Group",
        texts: &[STB_MIT, IJG, JDCOLEXT],
    },
    Borrowed {
        name: "png",
        version: "0.18.1",
        origin: "stb and oxipng",
        texts: &[STB_MIT, OXIPNG],
    },
];

/// The components for the listed crates that are shipped, from the shipped `name version`
/// labels. A listed crate shipped at any other version is an error: look for its borrowed
/// code again.
pub(crate) fn components(shipped: &[String]) -> Result<Vec<Component>, String> {
    let mut found = Vec::new();
    for entry in LISTED {
        let exact = format!("{} {}", entry.name, entry.version);
        let prefix = format!("{} ", entry.name);
        if let Some(other) = shipped
            .iter()
            .find(|label| label.starts_with(&prefix) && **label != exact)
        {
            return Err(format!(
                "{other} is shipped, but borrowed code is listed for {exact}: look for borrowed code again"
            ));
        }
        if shipped.contains(&exact) {
            found.push(Component {
                label: format!("{exact} (borrowed code: {})", entry.origin),
                texts: entry.texts.iter().map(|text| (*text).to_owned()).collect(),
            });
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::{LISTED, components};

    fn labels(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_listed_crate_at_its_version_brings_its_notices() {
        let found = components(&labels(&["png 0.18.1", "serde 1.0.200"])).unwrap();
        assert_eq!(found.len(), 1, "png only");
        assert!(
            found[0].label.starts_with("png 0.18.1 (borrowed code: "),
            "{}",
            found[0].label
        );
        assert!(
            found[0]
                .texts
                .iter()
                .any(|text| text.contains("Sean Barrett")),
            "stb's MIT text"
        );
    }

    #[test]
    fn another_version_of_a_listed_crate_fails() {
        let err = components(&labels(&["png 0.17.16"])).unwrap_err();
        assert!(err.contains("look for borrowed code again"), "{err}");
    }

    #[test]
    fn a_listed_crate_that_is_not_shipped_is_skipped() {
        let found = components(&labels(&["serde 1.0.200"])).unwrap();
        assert!(
            found.is_empty(),
            "image-webp and jpeg-decoder are not shipped"
        );
    }

    #[test]
    fn listed_texts_are_present_and_hold_no_local_path() {
        for entry in LISTED {
            assert!(!entry.texts.is_empty(), "{}", entry.name);
            for text in entry.texts {
                assert!(!text.trim().is_empty(), "{}", entry.name);
                assert!(!text.contains("/home/"), "{}", entry.name);
            }
        }
    }
}
