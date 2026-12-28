//! Puts one passage back as it was, leaving the rest of the newer text alone.

use super::{Change, Comparison, Passage, Side, Span};

/// Whether [`bring_back`] can put `passage` of the comparison of `old` and `new` back: it was
/// removed or reworded, and no open `%%` in it could turn the text after it into a comment.
pub fn can_bring_back(old: &str, new: &str, passage: &Passage) -> bool {
    let whole = |text: &str, span: Option<Span>| {
        let part = span.and_then(|span| text.get(span.start..span.end));
        part.is_some_and(|it| it.matches("%%").count().is_multiple_of(2))
    };
    let reworded =
        passage.kind_was.is_some() || passage.runs.iter().any(|run| run.side != Side::Both);
    whole(old, passage.was)
        && (passage.change == Change::Removed || (reworded && whole(new, passage.now)))
}

/// `new` with passage `index` of the comparison as it stood in `old`.
///
/// A removed one goes in again where it is shown, a reworded one gets its old words. `None`
/// for any passage that [cannot](can_bring_back) come back.
pub fn bring_back(old: &str, new: &str, found: &Comparison, index: usize) -> Option<String> {
    let passage = found.passages.get(index)?;
    if !can_bring_back(old, new, passage) {
        return None;
    }
    let was = passage.was?;
    let Some(now) = passage.now else {
        return insert(old, new, found.passages.get(..index)?, was);
    };
    let text = old.get(was.start..was.end)?;
    let (head, tail) = (new.get(..now.start)?, new.get(now.end..)?);
    Some(format!("{head}{text}{tail}"))
}

/// `new` with the bytes `was` of `old` after the last passage of `before` it still has.
fn insert(old: &str, new: &str, before: &[Passage], was: Span) -> Option<String> {
    let above = old.get(..was.start)?;
    let indent = above.trim_end_matches(|c: char| c != '\n' && c.is_whitespace());
    let text = old.get(indent.len()..was.end)?;
    let gap = blank(above.get(above.trim_end().len()..)?);
    if let Some(now) = before.iter().rev().find_map(|passage| passage.now) {
        let (head, tail) = (new.get(..now.end)?, new.get(now.end..)?);
        return Some(format!("{head}{gap}{text}{tail}"));
    }
    if new.trim().is_empty() {
        return Some(text.to_owned());
    }
    let below = old.get(was.end..)?;
    let apart = blank(below.get(..below.len() - below.trim_start().len())?);
    Some(format!("{text}{apart}{new}"))
}

/// The line breaks of the blank space beside a passage; an empty line if there are none.
fn blank(space: &str) -> String {
    match space.matches('\n').count() {
        0 => "\n\n".to_owned(),
        lines => "\n".repeat(lines),
    }
}
