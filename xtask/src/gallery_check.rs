//! `cargo xtask gallery --check`: which gallery images no longer match the sources they were taken
//! from. It compares content hashes recorded in `docs/gallery/checked.toml`, so a picture taken
//! again that comes out identical is up to date. It only reports and never fails on stale images.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::failure::Failure;
use crate::gallery::{BUDGET, GATE, Screen, image, megabytes, screens, total_size};
use crate::gallery_hash::source_hash;
use crate::util::{read_optional, root, say, warn, write_atomic};

/// The recorded hashes, from the root.
pub(crate) const CHECKED: &str = "docs/gallery/checked.toml";
const HEADER: &str = "# Written by `cargo xtask gallery` from the screens' sources: a git object\n\
    # hash (SHA-1) of their content when each picture was taken. `--check` compares it with the\n\
    # working tree. Do not edit by hand.\n";

#[derive(Deserialize)]
struct Checked {
    #[serde(default)]
    hashes: BTreeMap<String, String>,
}

/// A shot's picture as it is on disk, and the hash of its sources now.
pub(crate) struct Taken {
    /// Shot name.
    pub(crate) shot: String,
    /// Whether the picture file exists.
    pub(crate) picture: bool,
    /// The content hash of the shot's sources now.
    pub(crate) hash: String,
}

/// The shots to take again, in the order given: those whose picture is missing, and those whose
/// hash is not the recorded one (a shot with no record counts as changed).
pub(crate) fn stale_shots(taken: &[Taken], recorded: &BTreeMap<String, String>) -> Vec<String> {
    taken
        .iter()
        .filter(|entry| !entry.picture || recorded.get(&entry.shot) != Some(&entry.hash))
        .map(|entry| entry.shot.clone())
        .collect()
}

/// The hashes in a `checked.toml` text; a text with no `[hashes]` table records nothing.
pub(crate) fn parse_checked(text: &str) -> Result<BTreeMap<String, String>, String> {
    toml::from_str::<Checked>(text)
        .map(|checked| checked.hashes)
        .map_err(|error| error.to_string())
}

/// The text of `checked.toml` for these hashes, sorted by shot name.
pub(crate) fn checked_text(hashes: &BTreeMap<String, String>) -> String {
    let rows: Vec<String> = hashes
        .iter()
        .map(|(shot, hash)| format!("\"{shot}\" = \"{hash}\"\n"))
        .collect();
    format!("{HEADER}\n[hashes]\n{}", rows.concat())
}

/// The recorded hashes on disk; none when the file is absent.
fn recorded() -> Result<BTreeMap<String, String>, Failure> {
    match read_optional(CHECKED) {
        None => Ok(BTreeMap::new()),
        Some(text) => {
            parse_checked(&text).map_err(|error| Failure::new(GATE, &format!("{CHECKED}: {error}")))
        },
    }
}

/// Records the source hash of every listed screen, as its picture was just taken from them.
pub(crate) fn record(screens: &[Screen]) -> Result<(), Failure> {
    let mut hashes = BTreeMap::new();
    for screen in screens {
        hashes.insert(screen.shot.clone(), source_hash(&screen.sources)?);
    }
    write_atomic(&root().join(CHECKED), checked_text(&hashes).as_bytes())
        .map_err(|error| Failure::new(GATE, &format!("cannot write {CHECKED}: {error}")))
}

/// Prints the stale and missing images and the size against the budget.
pub(crate) fn report() -> Result<(), Failure> {
    let screens = screens()?;
    let recorded = recorded()?;
    let mut taken = Vec::new();
    for screen in &screens {
        taken.push(Taken {
            shot: screen.shot.clone(),
            picture: root().join(image(&screen.shot)).is_file(),
            hash: source_hash(&screen.sources)?,
        });
    }
    let stale = stale_shots(&taken, &recorded);
    for shot in &stale {
        warn(&format!(
            "stale {}: missing, or its sources changed since it was taken",
            image(shot)
        ));
    }
    let total = total_size()?;
    say(&format!(
        "{} of {} images up to date, {} of {}",
        screens.len().saturating_sub(stale.len()),
        screens.len(),
        megabytes(total),
        megabytes(BUDGET)
    ));
    if !stale.is_empty() {
        say("run `cargo xtask gallery` to take them again");
    }
    Ok(())
}
