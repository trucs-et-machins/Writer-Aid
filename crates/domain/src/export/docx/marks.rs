//! Where the look of a line changes: emphasis, `~~strike~~`, size tags and `TK`.

use super::emphasis::{Mark, delimiters, paired};
use crate::markers::is_whole_word;
use crate::sizes::size_tags;

/// What changes at an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    /// Italics on or off.
    Italic,
    /// Bold on or off.
    Bold,
    /// Italics and bold on or off.
    Both,
    /// Strikethrough on or off.
    Strike,
    /// A `<big>` (`big`) or `<small>` tag opens (`open`) or closes.
    Size { big: bool, open: bool },
    /// The yellow highlight of a `TK` starts (`true`) or ends.
    Highlight(bool),
}

/// A place in a line where the look changes; the bytes `start..end` are markers, not text
/// (empty for a highlight, which keeps the `TK`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Edge {
    /// Byte offset where the markers start.
    pub(super) start: usize,
    /// Byte offset just past them.
    pub(super) end: usize,
    /// What changes.
    pub(super) switch: Switch,
}

/// Every edge of `line`, in order; unpaired markers are plain text.
pub(super) fn edges(line: &str) -> Vec<Edge> {
    let mut found: Vec<Edge> = paired(&delimiters(line))
        .into_iter()
        .map(|delim| Edge {
            start: delim.start,
            end: delim.start + delim.len,
            switch: match delim.mark {
                Mark::Italic => Switch::Italic,
                Mark::Bold => Switch::Bold,
                Mark::Both => Switch::Both,
            },
        })
        .collect();
    found.extend(strikes(line));
    found.extend(size_tags(line).into_iter().map(|tag| Edge {
        start: tag.start,
        end: tag.end,
        switch: Switch::Size {
            big: tag.big,
            open: tag.open,
        },
    }));
    for (at, _) in line.match_indices("TK") {
        if is_whole_word(line, at) {
            found.push(point(at, Switch::Highlight(true)));
            found.push(point(at + 2, Switch::Highlight(false)));
        }
    }
    found.sort_by_key(|edge| edge.start);
    found
}

const fn point(at: usize, switch: Switch) -> Edge {
    Edge {
        start: at,
        end: at,
        switch,
    }
}

/// Every `~~` that pairs with the next one; a third `~` or a lone `~~` is plain text.
fn strikes(line: &str) -> Vec<Edge> {
    let mut marks = Vec::new();
    let mut from = 0;
    while let Some(found) = line.get(from..).and_then(|rest| rest.find('~')) {
        let at = from + found;
        let len = line
            .get(at..)
            .map_or(0, |rest| rest.len() - rest.trim_start_matches('~').len());
        if len == 2 {
            marks.push(at);
        }
        from = at + len.max(1);
    }
    let (pairs, _lone) = marks.as_chunks::<2>();
    pairs
        .iter()
        .flatten()
        .map(|&at| Edge {
            start: at,
            end: at + 2,
            switch: Switch::Strike,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Switch, edges, strikes};

    #[test]
    fn strikes_pair_in_order() {
        assert_eq!(strikes("a ~~b~~ c ~~d").len(), 2, "the lone one stays");
        assert!(strikes("~~~a~~~").is_empty(), "three tildes are text");
    }

    #[test]
    fn tk_is_a_highlight_that_keeps_its_text() {
        let found = edges("TK-coloured, ATK, TKO");
        let highlights: Vec<(usize, usize)> = found
            .iter()
            .filter(|edge| matches!(edge.switch, Switch::Highlight(_)))
            .map(|edge| (edge.start, edge.end))
            .collect();
        assert_eq!(highlights, [(0, 0), (2, 2)], "only the whole word");
    }
}
