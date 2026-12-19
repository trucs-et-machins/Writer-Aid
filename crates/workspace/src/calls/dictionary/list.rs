//! The text of a dictionary page: a header, then one line per word with the time it was
//! added, a line with the time of the last Clear, and one line per removed word with the
//! time it was removed. Copies merge without a Clear or a removal undone.

use std::collections::BTreeMap;

use wa_domain::Timestamp;

/// First paragraph of the page; the list follows after a blank line.
const HEADER: &str = "Words added to the spelling dictionary, one per line with the time \
it was added. Writer Aid keeps this page hidden. Please keep it.";
/// Starts the line holding the time of the last Clear; a word never starts with a tab.
const CLEARED: &str = "\tcleared\t";
/// Starts a line holding a removal time, a tab, then the word. Builds before 0.5.3 skip it.
const REMOVED: &str = "\tremoved\t";

/// The words of one dictionary page, or of all of them merged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WordList {
    /// When the list was last cleared (milliseconds; 0 if never).
    pub cleared: i64,
    /// Each word and when it was added (milliseconds; 0 if unknown).
    pub words: BTreeMap<String, i64>,
    /// Each removed word not added again since, and when it was removed (milliseconds).
    pub removed: BTreeMap<String, i64>,
}

impl WordList {
    /// Reads a page body; lines it does not understand are skipped.
    pub(crate) fn parse(body: &str) -> Self {
        let mut list = Self::default();
        let rest = body.split_once("\n\n").map_or("", |(_, rest)| rest);
        for line in rest.lines() {
            if let Some(time) = line.strip_prefix(CLEARED) {
                list.cleared = list.cleared.max(time.trim().parse().unwrap_or(0));
            } else if let Some(entry) = line.strip_prefix(REMOVED) {
                let (time, word) = entry.split_once('\t').unwrap_or(("0", ""));
                note(
                    &mut list.removed,
                    word.trim(),
                    time.trim().parse().unwrap_or(0),
                );
            } else {
                let (word, added) = line.split_once('\t').unwrap_or((line, "0"));
                note(
                    &mut list.words,
                    word.trim(),
                    added.trim().parse().unwrap_or(0),
                );
            }
        }
        list.settle();
        list
    }

    /// The page body holding this list.
    pub(crate) fn body(&self) -> String {
        let mut lines = vec![format!("{HEADER}\n\n{CLEARED}{}", self.cleared)];
        lines.extend(
            self.words
                .iter()
                .map(|(word, added)| format!("{word}\t{added}")),
        );
        lines.extend(
            self.removed
                .iter()
                .map(|(word, removed)| format!("{REMOVED}{removed}\t{word}")),
        );
        lines.join("\n")
    }

    /// Folds `other` in: the newest Clear wins, and a word stays only if its newest add is
    /// later than that Clear and than its newest removal.
    pub(crate) fn merge(&mut self, other: &Self) {
        self.cleared = self.cleared.max(other.cleared);
        for (word, &added) in &other.words {
            note(&mut self.words, word, added);
        }
        for (word, &removed) in &other.removed {
            note(&mut self.removed, word, removed);
        }
        self.settle();
    }

    /// Adds `word` at `now`, or later than the last Clear or its removal if the clock is
    /// behind them.
    pub(crate) fn add(&mut self, word: &str, now: Timestamp) {
        let removed = self.removed.remove(word).unwrap_or(0);
        let added = now
            .millis()
            .max(self.cleared.max(removed).saturating_add(1));
        self.words.insert(word.to_owned(), added);
    }

    /// Removes `word` at `now`, or later than its add if the clock is behind it.
    pub(crate) fn remove(&mut self, word: &str, now: Timestamp) {
        if let Some(added) = self.words.remove(word) {
            let removed = now.millis().max(added.saturating_add(1));
            self.removed.insert(word.to_owned(), removed);
        }
    }

    /// Empties the list at `now`, or later than the last Clear if the clock is behind it.
    pub(crate) fn clear(&mut self, now: Timestamp) {
        self.cleared = now.millis().max(self.cleared.saturating_add(1));
        self.words.clear();
        self.settle();
    }

    /// The words, sorted.
    pub(crate) fn sorted(&self) -> Vec<String> {
        self.words.keys().cloned().collect()
    }

    /// Drops what a Clear or a later add or removal outdates.
    fn settle(&mut self) {
        let cleared = self.cleared;
        let removed = &self.removed;
        self.words.retain(|word, added| {
            (cleared == 0 || *added > cleared) && removed.get(word).is_none_or(|time| time < added)
        });
        let words = &self.words;
        self.removed
            .retain(|word, time| *time > cleared && !words.contains_key(word));
    }
}

/// Keeps the newest time seen for `word`, if there is a word.
fn note(times: &mut BTreeMap<String, i64>, word: &str, time: i64) {
    if !word.is_empty() {
        let entry = times.entry(word.to_owned()).or_insert(time);
        *entry = (*entry).max(time);
    }
}

#[cfg(test)]
mod tests;
