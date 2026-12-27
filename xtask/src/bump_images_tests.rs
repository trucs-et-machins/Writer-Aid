//! Tests of the image gate in `cargo xtask bump`.

use super::bump_images::{bool_const, verdict, verdict_from_sources, version_const};
use crate::util::read_optional;

const GATE_RS: &str = "crates/app/src/attachments/gate.rs";
const STORY_MAPS_RS: &str = "crates/app/src/story_maps.rs";

fn gate_with(first: &str) -> String {
    format!("//! Gate.\n\n/// First.\npub(super) const FIRST_IMAGE_BUILD: &str = \"{first}\";\n")
}

fn maps_with(on: &str) -> String {
    format!("//! Maps.\npub(crate) const PICTURES_ON: bool = {on};\n")
}

#[test]
fn the_constants_are_read_from_their_declarations() {
    assert_eq!(
        version_const(&gate_with("0.7.0"), "FIRST_IMAGE_BUILD"),
        Some([0, 7, 0]),
        "version"
    );
    assert_eq!(
        bool_const(&maps_with("true"), "PICTURES_ON"),
        Some(true),
        "on"
    );
    assert_eq!(
        bool_const(&maps_with("false"), "PICTURES_ON"),
        Some(false),
        "off"
    );
}

#[test]
fn a_constant_that_cannot_be_read_is_never_a_pass() {
    assert_eq!(version_const("", "FIRST_IMAGE_BUILD"), None, "absent");
    assert_eq!(
        version_const(
            &format!("{}{}", gate_with("0.7.0"), gate_with("0.8.0")),
            "FIRST_IMAGE_BUILD"
        ),
        None,
        "declared twice"
    );
    assert_eq!(
        version_const(&gate_with("0.7"), "FIRST_IMAGE_BUILD"),
        None,
        "not X.Y.Z"
    );
    assert_eq!(
        version_const(&gate_with("v0.7.0"), "FIRST_IMAGE_BUILD"),
        None,
        "a v prefix"
    );
    assert_eq!(
        bool_const(&maps_with("yes"), "PICTURES_ON"),
        None,
        "not a bool"
    );
    assert_eq!(bool_const("", "PICTURES_ON"), None, "absent");
    let read_verdict = verdict_from_sources("", &maps_with("true"), [0, 6, 1], [0, 6, 2]);
    assert!(read_verdict.is_err(), "missing gate constant");
    let maps_verdict = verdict_from_sources(&gate_with("0.7.0"), "", [0, 6, 1], [0, 6, 2]);
    assert!(maps_verdict.is_err(), "missing switch");
}

#[test]
fn a_release_already_shipped_with_images_is_not_checked() {
    assert!(
        verdict([0, 7, 0], [0, 7, 1], [0, 7, 0], true).is_ok(),
        "same as first"
    );
    assert!(
        verdict([0, 8, 0], [0, 8, 1], [0, 7, 0], true).is_ok(),
        "above first"
    );
}

#[test]
fn the_first_image_release_must_carry_the_constant_exactly() {
    assert!(
        verdict([0, 6, 1], [0, 7, 0], [0, 7, 0], true).is_ok(),
        "the constant's own version"
    );
    let high = verdict([0, 6, 1], [0, 7, 1], [0, 7, 0], true).unwrap_err();
    assert!(high.contains("0.7.1"), "names the version to use: {high}");
    assert!(
        high.contains("FIRST_IMAGE_BUILD"),
        "names the constant: {high}"
    );
    assert!(high.contains(GATE_RS), "names the file: {high}");
    assert!(high.contains("\"0.7.1\""), "names the value: {high}");
    let raise = verdict([0, 6, 1], [0, 8, 0], [0, 7, 0], false).unwrap_err();
    assert!(
        raise.contains("\"0.8.0\""),
        "a jump past the constant: {raise}"
    );
}

#[test]
fn a_release_below_the_constant_is_refused_only_when_it_can_add_images() {
    let on = verdict([0, 6, 1], [0, 6, 2], [0, 7, 0], true).unwrap_err();
    assert!(on.contains("0.6.2"), "names the build: {on}");
    assert!(on.contains(STORY_MAPS_RS), "names the switch's file: {on}");
    assert!(on.contains("0.7.0"), "names the release to wait for: {on}");
    assert!(
        verdict([0, 6, 1], [0, 6, 2], [0, 7, 0], false).is_ok(),
        "pictures off"
    );
}

#[test]
fn the_real_files_hold_both_constants() {
    let gate = read_optional(GATE_RS).expect("gate.rs must exist");
    let maps = read_optional(STORY_MAPS_RS).expect("story_maps.rs must exist");
    assert!(
        version_const(&gate, "FIRST_IMAGE_BUILD").is_some(),
        "FIRST_IMAGE_BUILD is read"
    );
    assert!(
        bool_const(&maps, "PICTURES_ON").is_some(),
        "PICTURES_ON is read"
    );
}
