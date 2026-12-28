//! The darlings jar (ADR 0037): long cuts kept on the device where they were made.

pub(crate) mod notice;

use core::ops::Range;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ids::{Id, PageId};
use crate::page::Extra;
use crate::time::{DayKey, Timestamp};

/// How many days on which the app was opened a cut stays.
pub const CUT_DAYS: u32 = 90;
/// Characters of context kept on each side of a cut.
const CONTEXT_CHARS: usize = 32;

/// Tag for [`CutId`].
#[derive(Debug)]
pub struct CutTag;
/// Identifies a long cut kept in the darlings jar of one device (ADR 0037).
pub type CutId = Id<CutTag>;

/// A long passage that left a page. Stored on one device only, never synced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cut {
    /// Random id; also the file name.
    pub id: CutId,
    /// The page it was cut from.
    pub page: PageId,
    /// That page's title at the time.
    pub title: String,
    /// The passage, exactly as it was.
    pub text: String,
    /// Up to 32 characters just before it.
    #[serde(default)]
    pub before: String,
    /// Up to 32 characters just after it.
    #[serde(default)]
    pub after: String,
    /// When it was cut.
    pub at: Timestamp,
    /// The day of the jar it was cut on; see [`CutDays`].
    pub day: u32,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Cut {
    /// The passage `range` of `body` with what stands around it; `None` off character
    /// boundaries.
    pub fn context(body: &str, range: &Range<usize>) -> Option<(String, String)> {
        let before = body.get(..range.start)?;
        let after = body.get(range.end..)?;
        let skip = before.chars().count().saturating_sub(CONTEXT_CHARS);
        Some((
            before.chars().skip(skip).collect(),
            after.chars().take(CONTEXT_CHARS).collect(),
        ))
    }

    /// Days on which the app is opened until it leaves the jar, counted on day `today`.
    pub const fn days_left(&self, today: u32) -> u32 {
        CUT_DAYS.saturating_sub(today.saturating_sub(self.day))
    }

    /// The byte offset in `body` where the passage belongs: between the characters that
    /// stood on both sides of it, else beside those of one side. `None` when that place is
    /// gone or there are two of them.
    pub fn place(&self, body: &str) -> Option<usize> {
        let (before, after) = (self.before.as_str(), self.after.as_str());
        if before.trim().is_empty() && after.trim().is_empty() {
            return body.trim().is_empty().then_some(0);
        }
        let both = joints(before, after);
        for (needle, at) in both {
            if let Some(found) = once(body, &needle) {
                return Some(found + at);
            }
        }
        if !after.trim().is_empty()
            && let Some(found) = once(body, after)
        {
            return Some(found);
        }
        if before.trim().is_empty() {
            return None;
        }
        once(body, before).map(|found| found + before.len())
    }

    /// What to insert at byte `at` of `body`: the passage, with the blank space that stood
    /// around it where `body` has none there now.
    pub fn fitted(&self, body: &str, at: usize) -> String {
        let blank = char::is_whitespace;
        let words_end = self.before.trim_end().len();
        let words_start = self.after.len() - self.after.trim_start().len();
        let mut lead = self.before.get(words_end..).unwrap_or_default();
        let mut trail = self.after.get(..words_start).unwrap_or_default();
        let above = body.get(..at).unwrap_or_default();
        let below = body.get(at..).unwrap_or_default();
        if above.is_empty() || above.ends_with(blank) {
            lead = "";
        }
        if below.is_empty() || below.starts_with(blank) {
            trail = "";
        }
        format!("{lead}{}{trail}", self.text)
    }

    /// What to insert at the end of `body`: the passage as a paragraph of its own.
    pub fn at_end(&self, body: &str) -> String {
        let gap = match body {
            "" => "",
            _ if body.ends_with("\n\n") => "",
            _ if body.ends_with('\n') => "\n",
            _ => "\n\n",
        };
        format!("{gap}{}", self.text)
    }
}

/// What may stand where the passage was, each with the offset of the passage in it: both
/// sides as they were, or with the blank space between them that the cut took along.
fn joints(before: &str, after: &str) -> [(String, usize); 2] {
    let (head, tail) = (before.trim_end(), after.trim_start());
    [
        (format!("{before}{after}"), before.len()),
        (format!("{head}{after}"), head.len()),
    ]
    .map(|(needle, at)| {
        if head.is_empty() || tail.is_empty() {
            (String::new(), 0)
        } else {
            (needle, at)
        }
    })
}

/// Where `needle` starts in `body`, if exactly once.
fn once(body: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    let first = body.find(needle)?;
    (body.rfind(needle) == Some(first)).then_some(first)
}

/// The jar's own count of days: one more for each date it had not seen, however far the
/// clock jumped, so a wrong clock never empties the jar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutDays {
    /// Days counted before `seen` began.
    #[serde(default)]
    pub base: u32,
    /// The dates seen (UTC).
    #[serde(default)]
    pub seen: BTreeSet<DayKey>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl CutDays {
    /// A count that goes on from day `newest`, when the old one was lost: no cut gets older.
    pub fn after_loss(newest: u32) -> Self {
        Self {
            base: newest.saturating_sub(1),
            ..Self::default()
        }
    }

    /// The day of the jar.
    pub fn today(&self) -> u32 {
        let seen = u32::try_from(self.seen.len()).unwrap_or(u32::MAX);
        self.base.saturating_add(seen)
    }

    /// Notes that the app is open on `date`; true if that starts a new day.
    pub fn see(&mut self, date: DayKey) -> bool {
        self.seen.insert(date)
    }
}

#[cfg(test)]
mod tests;
