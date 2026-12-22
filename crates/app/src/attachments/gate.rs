//! The device check: the first image or pin waits until every listed device can keep it.
//!
//! A build older than [`FIRST_IMAGE_BUILD`], or one whose version cannot be read, cannot see
//! `attachments/` and `blobs/` (ADR 0027). The writer may go on once with `anyway`.

/// The first release that knows images. Keep in step with `docs/guides/releases.md`.
pub(super) const FIRST_IMAGE_BUILD: &str = "0.7.0";

/// One device from the device list: its name and the build it last wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DeviceBuild {
    /// The device's name, as the writer gave it.
    pub(super) name: String,
    /// The build string the device wrote, if it wrote one.
    pub(super) build: Option<String>,
}

/// What the check let through.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Passed {
    /// Every listed device can keep images.
    Clear,
    /// Some device is old, and the writer chose to go on once.
    Overridden {
        /// How many listed devices are old.
        count: usize,
    },
}

/// Checks the listed devices before the first image or pin.
///
/// # Errors
/// Returns the old devices when there are some and `anyway` is false.
pub(super) fn check(listed: &[DeviceBuild], anyway: bool) -> Result<Passed, Vec<DeviceBuild>> {
    let old: Vec<DeviceBuild> = listed
        .iter()
        .filter(|device| is_old(device.build.as_deref()))
        .cloned()
        .collect();
    if old.is_empty() {
        return Ok(Passed::Clear);
    }
    if !anyway {
        return Err(old);
    }
    log::warn!(
        "first image or pin allowed past {} older device build(s)",
        old.len()
    );
    Ok(Passed::Overridden { count: old.len() })
}

/// True when a device with this build cannot keep images.
pub(super) fn is_old(build: Option<&str>) -> bool {
    build.is_none_or(|build| before(build, FIRST_IMAGE_BUILD))
}

/// True when `build` is an older release than `first`. Unreadable versions count as older.
pub(super) fn before(build: &str, first: &str) -> bool {
    match (numbers(build), numbers(first)) {
        (Some(build), Some(first)) => build < first,
        _ => true,
    }
}

/// The three numbers of a `major.minor.patch` version, or `None` for any other text.
fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.');
    let mut out = [0; 3];
    for slot in &mut out {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{DeviceBuild, FIRST_IMAGE_BUILD, Passed, before, check, is_old};

    fn device(name: &str, build: Option<&str>) -> DeviceBuild {
        DeviceBuild {
            name: name.to_owned(),
            build: build.map(str::to_owned),
        }
    }

    #[test]
    fn one_old_device_is_refused_and_named() {
        let listed = [
            device("Desk", Some(FIRST_IMAGE_BUILD)),
            device("Phone", Some("0.6.1")),
        ];
        let refused = check(&listed, false).expect_err("an old device must refuse");
        assert_eq!(refused, vec![device("Phone", Some("0.6.1"))]);
    }

    #[test]
    fn a_missing_build_counts_as_old() {
        assert!(is_old(None));
        assert_eq!(
            check(&[device("Old", None)], false).map_err(|old| old.len()),
            Err(1)
        );
    }

    #[test]
    fn this_device_alone_on_a_current_build_is_clear() {
        let listed = [device("Desk", Some(FIRST_IMAGE_BUILD))];
        assert_eq!(check(&listed, false), Ok(Passed::Clear));
    }

    #[test]
    fn a_device_removed_from_the_list_no_longer_refuses() {
        assert_eq!(check(&[], false), Ok(Passed::Clear));
        let listed = [device("Desk", Some("0.7.1"))];
        assert_eq!(check(&listed, false), Ok(Passed::Clear));
    }

    #[test]
    fn anyway_lets_one_old_device_through() {
        let listed = [device("Phone", Some("0.6.1"))];
        assert_eq!(check(&listed, true), Ok(Passed::Overridden { count: 1 }));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(before("0.9.0", "0.10.0"));
        assert!(!before("0.10.0", "0.9.0"));
        assert!(!before("0.7.0", "0.7.0"));
        assert!(before("0.6.9", "0.7.0"));
    }

    #[test]
    fn unparsable_builds_count_as_old() {
        for build in [
            "",
            "garbage",
            "0.7",
            "0.7.0.1",
            "0.7.x",
            "0.7.0-rc1",
            "0..1",
            "+0.7.0",
        ] {
            assert!(is_old(Some(build)), "{build:?} must count as old");
        }
    }

    #[test]
    fn huge_numbers_do_not_wrap() {
        assert!(is_old(Some("99999999999999999999999.0.0")));
    }
}
