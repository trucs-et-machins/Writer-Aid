//! `cargo xtask gallery --check`: which gallery images are older than their screen's sources.
//! It only reports and never fails on stale images: the gallery is refreshed by hand.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::failure::Failure;
use crate::gallery::{BUDGET, GATE, image, megabytes, screens, total_size};
use crate::util::{capture, cmd, root, say, warn};

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn committed_at(paths: &[&str]) -> Result<u64, Failure> {
    let mut args = vec!["log", "-1", "--format=%ct", "--"];
    args.extend_from_slice(paths);
    let text = capture(GATE, &mut cmd("git", &args))?;
    Ok(text.trim().parse().unwrap_or(0))
}

/// The newest modification time among `paths` changed but not committed.
fn edited_at(paths: &[&str]) -> Result<u64, Failure> {
    let mut args = vec!["status", "--porcelain=v1", "--untracked-files=all", "--"];
    args.extend_from_slice(paths);
    let text = capture(GATE, &mut cmd("git", &args))?;
    let newest = text
        .lines()
        .filter_map(|line| line.get(3..))
        .map(|path| path.rsplit(" -> ").next().unwrap_or(path))
        .map(|path| {
            std::fs::metadata(root().join(path))
                .and_then(|meta| meta.modified())
                .map_or_else(|_| seconds(SystemTime::now()), seconds)
        })
        .max();
    Ok(newest.unwrap_or(0))
}

/// When `paths` last changed: the later of their last commit and any uncommitted edit.
pub(crate) fn changed_at(paths: &[&str]) -> Result<u64, Failure> {
    Ok(committed_at(paths)?.max(edited_at(paths)?))
}

/// Prints the stale and missing images and the size against the budget.
pub(crate) fn report() -> Result<(), Failure> {
    let screens = screens()?;
    let mut stale = 0_usize;
    for screen in &screens {
        let picture = image(&screen.shot);
        if !root().join(&picture).is_file() {
            warn(&format!("missing {picture}"));
            stale = stale.saturating_add(1);
            continue;
        }
        let sources: Vec<&str> = screen.sources.iter().map(String::as_str).collect();
        let taken = changed_at(&[picture.as_str()])?;
        let edited = changed_at(&sources)?;
        if edited > taken {
            warn(&format!(
                "stale {picture}: {} changed after it was taken",
                sources.join(", ")
            ));
            stale = stale.saturating_add(1);
        }
    }
    let total = total_size()?;
    say(&format!(
        "{} of {} images up to date, {} of {}",
        screens.len().saturating_sub(stale),
        screens.len(),
        megabytes(total),
        megabytes(BUDGET)
    ));
    if stale > 0 {
        say("run `cargo xtask gallery` to take them again");
    }
    Ok(())
}
