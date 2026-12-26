//! The image gate against the release: `cargo xtask bump` refuses a version that would leave
//! `FIRST_IMAGE_BUILD` (the first build that can see images) out of step with the build released.

use crate::bump::{GATE, parse_version};
use crate::failure::Failure;
use crate::util::read;

const GATE_RS: &str = "crates/app/src/attachments/gate.rs";
const STORY_MAPS_RS: &str = "crates/app/src/story_maps.rs";
const FIRST: &str = "FIRST_IMAGE_BUILD";
const PICTURES: &str = "PICTURES_ON";

/// The text of the one declaration of `const name:`, after its `=` and up to its `;`.
fn value_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let head = format!("const {name}:");
    let mut found = text.match_indices(&head);
    let (at, _) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let statement = text.get(at..)?;
    let statement = statement.get(..statement.find(';')?)?;
    statement.split_once('=').map(|(_, value)| value.trim())
}

/// The version in the string constant `name`; `None` unless it is a plain `X.Y.Z`.
pub(crate) fn version_const(text: &str, name: &str) -> Option<[u64; 3]> {
    let quoted = value_of(text, name)?;
    parse_version(quoted.strip_prefix('"')?.strip_suffix('"')?)
}

/// The value of the boolean constant `name`; `None` unless it is `true` or `false`.
pub(crate) fn bool_const(text: &str, name: &str) -> Option<bool> {
    match value_of(text, name)? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn show(version: [u64; 3]) -> String {
    let [major, minor, patch] = version;
    format!("{major}.{minor}.{patch}")
}

/// Whether releasing `next` over `current` keeps the gate in step. `first` is the first build
/// that can see images; `pictures_on` says whether `next` can add them.
pub(crate) fn verdict(
    current: [u64; 3],
    next: [u64; 3],
    first: [u64; 3],
    pictures_on: bool,
) -> Result<(), String> {
    if current >= first {
        Ok(())
    } else if next > first {
        Err(format!(
            "the first release that can add images must be {}: set {FIRST} in {GATE_RS} \
             to \"{}\" in this same pull request (it is {} now)",
            show(next),
            show(next),
            show(first)
        ))
    } else if next < first && pictures_on {
        Err(format!(
            "{} can add images (PICTURES_ON is true in {STORY_MAPS_RS}), but {FIRST} in {GATE_RS} \
             is {}, so the gate would call this build too old: release {} or later",
            show(next),
            show(first),
            show(first)
        ))
    } else {
        Ok(())
    }
}

/// The verdict for the texts of the two source files. A constant that cannot be found is an
/// error, never a pass.
pub(crate) fn verdict_from_sources(
    gate_text: &str,
    story_maps_text: &str,
    current: [u64; 3],
    next: [u64; 3],
) -> Result<(), String> {
    let first = version_const(gate_text, FIRST)
        .ok_or_else(|| format!("cannot read {FIRST} as X.Y.Z in {GATE_RS}"))?;
    let pictures = bool_const(story_maps_text, PICTURES)
        .ok_or_else(|| format!("cannot read {PICTURES} as true or false in {STORY_MAPS_RS}"))?;
    verdict(current, next, first, pictures)
}

/// Refuses the bump to `next` when the image gate and the release disagree, before anything is
/// written. `current` is the workspace version now.
pub(crate) fn check(current: &str, next: [u64; 3]) -> Result<(), Failure> {
    let old = parse_version(current)
        .ok_or_else(|| Failure::new(GATE, "the workspace version is not X.Y.Z"))?;
    let gate_text = read(GATE, GATE_RS)?;
    let story_maps_text = read(GATE, STORY_MAPS_RS)?;
    verdict_from_sources(&gate_text, &story_maps_text, old, next)
        .map_err(|message| Failure::new(GATE, &message))
}
