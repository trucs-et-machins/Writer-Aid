//! The wording of the older-devices question: one line per device, and what an older version
//! does with pictures and pins.

use wa_api::OldDevice;

/// What an older version does with pictures and pins, in two sentences.
pub(super) const EXPLANATION: &str = "Versions before 0.7.0 cannot show pictures or pins: they skip those files, so a map shows there as an empty note. Pictures and pins you add here stay hidden from them until they are updated, so update them first or go on anyway.";

/// A device as the list shows it: its name, then the build it last wrote.
pub fn device_line(device: &OldDevice) -> String {
    let version = device.build.as_deref().unwrap_or("unknown");
    format!("{}, version {version}", device.name)
}

#[cfg(test)]
mod tests {
    use wa_api::OldDevice;

    use super::{EXPLANATION, device_line};

    fn device(name: &str, build: Option<&str>) -> OldDevice {
        OldDevice {
            name: name.to_owned(),
            build: build.map(str::to_owned),
        }
    }

    #[test]
    fn a_device_with_a_build_names_it() {
        assert_eq!(
            device_line(&device("Old tablet", Some("0.6.1"))),
            "Old tablet, version 0.6.1"
        );
    }

    #[test]
    fn a_device_without_a_build_says_the_version_is_unknown() {
        assert_eq!(
            device_line(&device("Laptop", None)),
            "Laptop, version unknown"
        );
    }

    #[test]
    fn the_explanation_is_two_sentences() {
        let sentences = EXPLANATION.matches(". ").count() + usize::from(EXPLANATION.ends_with('.'));
        assert_eq!(sentences, 2, "{EXPLANATION}");
    }
}
