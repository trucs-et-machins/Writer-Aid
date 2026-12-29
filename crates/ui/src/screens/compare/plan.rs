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

/// The rows of `passages`. Those at `kept` places of the older text stay in view: the writer
/// has just brought them back, or has been given them to read on from.
pub fn rows(passages: &[Passage], kept: &[Span]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut from = 0;
    let still =
        |it: &Passage| it.change == Change::Same && !it.was.is_some_and(|was| kept.contains(&was));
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

/// Which of `stops` comes next; at the last or the first it stays there.
///
/// That is the one after (or before) the passage the reader went to last, if it is still `here`
/// on screen, be it a change or not any more. Else it is the nearest one from where they
/// scrolled to: `places` tells where each stop is.
pub fn jump(
    stops: &[usize],
    places: &[Place],
    here: Option<usize>,
    forward: bool,
) -> Option<usize> {
    let next = match (here, forward) {
        (Some(at), true) => stops.iter().position(|stop| *stop > at),
        (Some(at), false) => stops.iter().rposition(|stop| *stop < at),
        (None, true) => places.iter().position(|it| *it != Place::Above),
        (None, false) => places.iter().rposition(|it| *it != Place::Below),
    };
    let end = if forward { stops.last() } else { stops.first() };
    next.and_then(|next| stops.get(next)).or(end).copied()
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
