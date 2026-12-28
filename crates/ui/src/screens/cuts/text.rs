//! What the jar says about its cuts.

use wa_api::{CutEntry, CutList, CutPage};
use wa_domain::Timestamp;

use crate::clock;
use crate::screens::page::text::{shown_title, words};
use crate::screens::search::kit::count;

/// The line above the list.
pub const NOTE: &str = "Long cuts made on this device, kept for 90 days on which you open the app.";
/// From how many days left the list says so.
const LAST_DAYS: u32 = 7;

/// The empty jar, while long cuts are kept or not.
pub const fn nothing(keep: bool) -> &'static str {
    if keep {
        "When more than 40 words leave a page, they wait here for 90 days on which you open the app. They stay on this device."
    } else {
        "Long cuts are not kept now. Turn on “Keep long cuts” in Settings, under Writing."
    }
}

/// "212 words · yesterday".
pub fn meta(cut: &CutEntry, now: Timestamp) -> String {
    format!("{} · {}", words(cut.words), clock::ago(now, cut.at))
}

/// The page's title, and where that page is if it is not in its place.
pub fn title(cut: &CutEntry) -> String {
    let title = shown_title(&cut.title);
    match cut.now {
        CutPage::Here => title,
        CutPage::Trashed => format!("{title} (in the trash)"),
        CutPage::Gone => format!("{title} (deleted)"),
    }
}

/// "5 days left", in the last week only.
pub fn leaving(days_left: u32) -> Option<String> {
    match days_left {
        0 | 1 => Some("1 day left".to_owned()),
        2..=LAST_DAYS => Some(format!("{days_left} days left")),
        _ => None,
    }
}

/// Why a cut cannot be put back, and what to do instead.
pub const fn stuck(now: CutPage) -> Option<&'static str> {
    match now {
        CutPage::Here => None,
        CutPage::Trashed => {
            Some("Its page is in the trash. Restore the page first to put this back.")
        },
        CutPage::Gone => Some("Its page was deleted, so there is no place to put this back."),
    }
}

fn some(number: u32, one: &str, many: &str) -> String {
    count(usize::try_from(number).unwrap_or(usize::MAX), one, many)
}

/// The calm line about files that could not be read.
pub fn unreadable(files: u32) -> Option<String> {
    (files > 0).then(|| {
        let stay = if files == 1 { "It stays" } else { "They stay" };
        let cuts = some(files, "cut", "cuts");
        format!("{cuts} could not be read. {stay} until you empty the jar.")
    })
}

/// What emptying the jar deletes.
pub fn emptying(jar: &CutList) -> String {
    let held = u32::try_from(jar.cuts.len()).unwrap_or(u32::MAX);
    let read = some(held, "cut", "cuts");
    match (held, jar.unreadable) {
        (_, 0) => format!("Emptying it deletes {read}."),
        (0, damaged) => format!(
            "Emptying it deletes {} that could not be read.",
            some(damaged, "cut", "cuts")
        ),
        (_, damaged) => {
            format!("Emptying it deletes {read}, and {damaged} that could not be read.")
        },
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
pub mod tests;
