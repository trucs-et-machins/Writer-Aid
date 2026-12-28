//! What the comparison shows of its passages: which are folded, and where the jumps stop.

use wa_domain::{Change, Passage, Span};

/// Unchanged passages kept on each side of a change, so it is read in its place.
const AROUND: usize = 1;
/// Fewer unchanged passages than this are shown, not folded: the line would save nothing.
const LEAST: usize = 2;

/// One line of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// This passage.
    Passage(usize),
    /// The unchanged passages from the first up to, not including, the second.
    Fold(usize, usize),
}

/// The rows of `passages`. Those at `pinned` places of the older text stay in view: the
/// writer has just brought them back.
pub fn rows(passages: &[Passage], pinned: &[Span]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut from = 0;
    let still = |it: &Passage| {
        it.change == Change::Same && !it.was.is_some_and(|was| pinned.contains(&was))
    };
    while from < passages.len() {
        let rest = passages.iter().skip(from);
        let calm = rest.take_while(|it| still(it)).count();
        let to = from + calm;
        let first = if from == 0 { 0 } else { from + AROUND };
        let last = if to == passages.len() {
            to
        } else {
            to.saturating_sub(AROUND)
        };
        if last >= first + LEAST {
            rows.extend((from..first).map(Row::Passage));
            rows.push(Row::Fold(first, last));
            rows.extend((last..to).map(Row::Passage));
        } else {
            rows.extend((from..to).map(Row::Passage));
        }
        if to < passages.len() {
            rows.push(Row::Passage(to));
        }
        from = to + 1;
    }
    rows
}

/// The passages the jumps stop at, in order. A moved one counts once, where it is now.
pub fn stops(passages: &[Passage]) -> Vec<usize> {
    let all = passages.iter().enumerate();
    all.filter(|(_, it)| !matches!(it.change, Change::Same | Change::MovedAway(_)))
        .map(|(index, _)| index)
        .collect()
}

/// Where a change is, seen from the part of the text on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Further up.
    Above,
    /// On screen, at least a part of it.
    Seen,
    /// Further down.
    Below,
}

/// The next stop: after (or before) stop `at` while that is still on screen, else the nearest
/// one from where the reader scrolled to. The last and the first stop answer themselves.
pub fn jump(at: Option<usize>, places: &[Place], forward: bool) -> Option<usize> {
    let last = places.len().checked_sub(1)?;
    if let Some(at) = at.filter(|at| places.get(*at) == Some(&Place::Seen)) {
        return Some(if forward {
            last.min(at + 1)
        } else {
            at.saturating_sub(1)
        });
    }
    Some(if forward {
        let next = places.iter().position(|it| *it != Place::Above);
        next.unwrap_or(last)
    } else {
        let before = places.iter().rposition(|it| *it != Place::Below);
        before.unwrap_or(0)
    })
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
