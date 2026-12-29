//! What the comparison says in words.

use core::cmp::Ordering;

use wa_api::SnapshotCompared;
use wa_domain::{Change, Passage, PassageKind, Side};

use crate::screens::search::kit::count;

/// The words quoted from a passage that moved away.
const QUOTED: usize = 7;

/// "3 paragraphs changed, 1 added · 42 words shorter".
pub fn summary(found: &SnapshotCompared) -> String {
    let passages = &found.text.passages;
    let of_sort = |of: fn(&Passage) -> bool| passages.iter().filter(|it| of(it)).count();
    let counted: Vec<(usize, &str)> = [
        (of_sort(|it| it.change == Change::Reworded), "changed"),
        (of_sort(|it| is_text(it, Change::Added)), "added"),
        (of_sort(|it| is_text(it, Change::Removed)), "removed"),
        (
            of_sort(|it| matches!(it.change, Change::MovedHere(_))),
            "moved",
        ),
    ]
    .into_iter()
    .filter(|(number, _)| *number > 0)
    .collect();
    let mut parts: Vec<String> = Vec::new();
    for (number, what) in counted {
        parts.push(if parts.is_empty() {
            format!("{} {what}", count(number, "paragraph", "paragraphs"))
        } else {
            format!("{number} {what}")
        });
    }
    let breaks = of_sort(|it| it.kind == PassageKind::Break && it.change != Change::Same);
    if breaks > 0 {
        parts.push(format!(
            "{} changed",
            count(breaks, "scene break", "scene breaks")
        ));
    }
    if parts.is_empty() {
        return "The text is the same.".to_owned();
    }
    format!(
        "{} · {}",
        parts.join(", "),
        length(found.earlier.words, found.words)
    )
}

fn is_text(passage: &Passage, change: Change) -> bool {
    passage.kind != PassageKind::Break && passage.change == change
}

/// "42 words shorter".
fn length(was: u32, now: u32) -> String {
    let by = usize::try_from(was.abs_diff(now)).unwrap_or(usize::MAX);
    match now.cmp(&was) {
        Ordering::Less => format!("{} shorter", count(by, "word", "words")),
        Ordering::Greater => format!("{} longer", count(by, "word", "words")),
        Ordering::Equal => "as long as before".to_owned(),
    }
}

/// What else differs, each a sentence.
pub fn also(found: &SnapshotCompared) -> Vec<String> {
    let title = found.title_was.as_ref().map(|title| {
        if title.trim().is_empty() {
            "It had no title then.".to_owned()
        } else {
            format!("Its title was “{title}”.")
        }
    });
    let details = found.details_differ.then(|| {
        "The synopsis, status or sheet differ too. Only the text is compared here.".to_owned()
    });
    let restyled = found.text.restyled;
    let style = (restyled > 0).then(|| {
        let where_to = count(restyled, "paragraph", "paragraphs");
        format!("In {where_to} only the style of quote marks, dots or spaces differs. That is not marked.")
    });
    [title, details, style].into_iter().flatten().collect()
}

/// The small line above a passage, saying what happened to it. Reworded ones have none: their
/// words show it.
pub fn label(index: usize, passage: &Passage) -> Option<String> {
    let what = match passage.change {
        Change::Added => Some("Added"),
        Change::Removed => Some("Removed"),
        Change::MovedHere(from) if from < index => Some("Moved here from further up"),
        Change::MovedHere(_) => Some("Moved here from further down"),
        Change::Same | Change::Reworded | Change::MovedAway(_) => None,
    };
    let kind = passage
        .kind_was
        .map(|was| format!("Now {}, was {}", kind(passage.kind), kind(was)));
    match (what, kind) {
        (Some(what), Some(kind)) => Some(format!("{what}. {kind}")),
        (what, kind) => kind.or_else(|| what.map(str::to_owned)),
    }
}

const fn kind(kind: PassageKind) -> &'static str {
    match kind {
        PassageKind::Text => "plain text",
        PassageKind::Heading(1) => "a large heading",
        PassageKind::Heading(2) => "a heading",
        PassageKind::Heading(_) => "a small heading",
        PassageKind::Quote => "a quote",
        PassageKind::Item => "a list item",
        PassageKind::Break => "a scene break",
    }
}

/// What stands where passage `index` was before it moved to `to`: how it starts.
pub fn moved_away(index: usize, to: usize, moved: Option<&Passage>) -> String {
    let runs = moved.map_or_default(|it| it.runs.as_slice());
    let text: String = runs
        .iter()
        .filter(|run| run.side != Side::Old)
        .map(|run| run.text.as_str())
        .collect();
    let mut words = text.split_whitespace();
    let start: Vec<&str> = words.by_ref().take(QUOTED).collect();
    let more = if words.next().is_some() { "…" } else { "" };
    let way = if to > index { "down" } else { "up" };
    format!("“{}{more}” moved further {way}", start.join(" "))
}

/// The line that stands for folded passages.
pub fn folded(number: usize) -> String {
    format!("{number} paragraphs unchanged")
}

/// Where the reader is among the changes.
pub fn position(at: Option<usize>, stops: usize) -> String {
    match at {
        _ if stops == 0 => "No changes".to_owned(),
        Some(at) => format!("Change {} of {stops}", at + 1),
        None => count(stops, "change", "changes"),
    }
}

/// What the button on a passage that can come back says.
pub const fn back(passage: &Passage) -> &'static str {
    match passage.change {
        Change::Added => "Take this out",
        Change::Removed => "Bring back",
        Change::Same | Change::Reworded | Change::MovedHere(_) | Change::MovedAway(_) => {
            "Bring back the old wording"
        },
    }
}

/// The icon of that button: taking out, or undoing.
pub const fn back_icon(passage: &Passage) -> &'static str {
    if matches!(passage.change, Change::Added) {
        "delete"
    } else {
        "undo"
    }
}

/// What the toast says once a passage is brought back or taken out.
pub const fn toast(change: Change) -> &'static str {
    if matches!(change, Change::Added) {
        "Taken out of the page."
    } else {
        "Brought back into the page."
    }
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
