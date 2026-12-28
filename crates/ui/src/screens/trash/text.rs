//! What the trash says: where a page was, what comes back, what a deletion takes.

use wa_api::{ParentNow, Restored, TrashEntry};
use wa_domain::{Behavior, Timestamp};

use super::ask::Asked;
use crate::clock;
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::{count, kind_name};

/// What a deletion of several entries did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Pages deleted.
    pub deleted: u32,
    /// Entries kept because they changed since the writer agreed.
    pub kept: u32,
    /// Whether an error or a lock stopped it.
    pub stopped: bool,
}

fn some(number: u32, one: &str, many: &str) -> String {
    count(usize::try_from(number).unwrap_or(usize::MAX), one, many)
}

fn pages(number: u32) -> String {
    some(number, "page", "pages")
}

/// The line above the list. Pages, not entries: a chapter counts with its scenes.
pub fn summary(list: &[TrashEntry]) -> String {
    let all = list.iter().filter(|entry| entry.outermost);
    let total = all.fold(0_u32, |sum, entry| sum.saturating_add(entry.purges));
    format!(
        "{}, newest first. They stay until you delete them.",
        pages(total)
    )
}

/// "Scene · in the trash since yesterday · 312 words".
pub fn meta(entry: &TrashEntry, now: Timestamp) -> String {
    let kind = kind_name(entry.kind.as_str());
    let when = clock::ago(now, entry.trashed);
    let words = some(entry.words, "word", "words");
    format!("{kind} · trashed {when} · {words}")
}

/// Where the page was, and whether that place is still there.
pub fn place(entry: &TrashEntry) -> String {
    let home = match entry.behavior {
        Behavior::Capture => return "Was in the Inbox".to_owned(),
        Behavior::Manuscript => "the binder",
        Behavior::Bible | Behavior::Note | Behavior::Template => "the wiki",
    };
    let titles: Vec<String> = entry
        .crumbs
        .iter()
        .map(|crumb| shown_title(&crumb.title))
        .collect();
    match entry.parent {
        ParentNow::Top => format!("Was in {home}"),
        ParentNow::Here => format!("Was in {}", titles.join(" › ")),
        ParentNow::Trashed => format!("Was in {}, now in the trash too", titles.join(" › ")),
        ParentNow::Gone => format!("Was in {home}, under a page that is gone"),
    }
}

/// The pages below that a restore brings back too.
pub fn also(entry: &TrashEntry) -> Option<String> {
    (entry.with > 0).then(|| format!("With {} below it", pages(entry.with)))
}

/// What the writer reads after a restore.
pub fn restored_line(entry: &TrashEntry, restored: &Restored) -> String {
    let more = u32::try_from(restored.pages.len().saturating_sub(1)).unwrap_or(u32::MAX);
    let with = if more > 0 {
        format!(", with {} below it", pages(more))
    } else {
        String::new()
    };
    match (entry.behavior, restored.parent) {
        (Behavior::Capture, _) => format!("Back in the Inbox{with}."),
        (Behavior::Manuscript, ParentNow::Trashed) => format!(
            "Restored{with}. The page it was in is still in the trash, so it stands on its own at the end of the binder."
        ),
        (Behavior::Manuscript, ParentNow::Gone) => format!(
            "Restored{with}. The page it was in is gone, so it stands on its own at the end of the binder."
        ),
        (Behavior::Manuscript, _) => format!("Back where it was{with}."),
        (Behavior::Bible | Behavior::Note | Behavior::Template, _) => {
            format!("Back in the wiki{with}.")
        },
    }
}

/// The headline of the question.
pub fn headline(asked: &Asked) -> String {
    match asked {
        Asked::One(entry) => format!("Delete “{}” for good?", shown_title(&entry.title)),
        Asked::All(_) => "Delete everything in the trash for good?".to_owned(),
    }
}

/// What the deletion takes, in one or two sentences.
pub fn taken(asked: &Asked) -> Vec<String> {
    let entries = asked.entries();
    let sum = |of: fn(&TrashEntry) -> u32| {
        entries
            .iter()
            .fold(0_u32, |sum, entry| sum.saturating_add(of(entry)))
    };
    let (total, snapshots) = (sum(|it| it.purges), sum(|it| it.snapshots));
    let kept = match snapshots {
        0 => String::new(),
        some_kept => format!(" and {}", some(some_kept, "snapshot", "snapshots")),
    };
    let (go, their) = if total == 1 && snapshots == 0 {
        ("goes", "its")
    } else {
        ("go", "their")
    };
    let mut lines = vec![format!(
        "{}{kept} {go}, with {their} marks, pins, relationships and pictures.",
        pages(total)
    )];
    if let Asked::One(entry) = asked {
        let others = entry.purges.saturating_sub(entry.with.saturating_add(1));
        if others > 0 {
            let (were, them) = if others == 1 {
                ("was", "it")
            } else {
                ("were", "them")
            };
            lines.push(format!(
                "That counts {} below it that {were} trashed at another time. To keep {them}, restore {them} first.",
                pages(others)
            ));
        }
    }
    lines
}

/// What the writer reads after a deletion that was not stopped.
pub fn outcome(done: Outcome) -> String {
    match (done.deleted, done.kept) {
        (0, 1) => "Not deleted: it changed since you looked. See what it says now, then decide."
            .to_owned(),
        (0, _) => "Nothing was deleted: the pages changed since you looked.".to_owned(),
        (deleted, 0) => format!("{} deleted for good.", pages(deleted)),
        (deleted, kept) => format!(
            "{} deleted for good. {} changed since you looked, and {} kept.",
            pages(deleted),
            some(kept, "other", "others"),
            if kept == 1 { "was" } else { "were" }
        ),
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
