//! Puts the passages of both texts in one reading order.

use std::collections::BTreeMap;

use super::align::Budget;
use super::pairs::Pair;
use super::runs;
use super::tokens::Token;
use super::units::Unit;
use super::{Change, Comparison, Passage, Side, Span};

/// The comparison made of `pairs`: the newer text in its order, and what is gone from it
/// where it stood, before what came in its place.
pub(super) fn assemble(
    old: &[Unit],
    new: &[Unit],
    pairs: &[Pair],
    budget: &mut Budget,
) -> Comparison {
    let end = Pair {
        old: old.len()..old.len(),
        new: new.len()..new.len(),
        moved: false,
    };
    let moved = || pairs.iter().filter(|pair| pair.moved);
    let mut page = Page {
        old,
        new,
        moved: moved().map(|pair| (pair.new.start, pair)).collect(),
        away: moved().map(|pair| (pair.old.start, 0)).collect(),
        done: Comparison::default(),
    };
    let (mut i, mut j) = (0, 0);
    for pair in pairs.iter().filter(|pair| !pair.moved).chain([&end]) {
        for at in i..pair.old.start {
            page.gone(at);
        }
        for at in j..pair.new.start {
            page.came(at, budget);
        }
        page.both(pair, Change::Same, budget);
        (i, j) = (pair.old.end, pair.new.end);
    }
    page.link();
    page.done
}

/// The comparison while it is written.
struct Page<'a> {
    old: &'a [Unit],
    new: &'a [Unit],
    /// The moved pairs by their passage in the newer text.
    moved: BTreeMap<usize, &'a Pair>,
    /// The moved passages of the older text, with their place in the comparison once written.
    away: BTreeMap<usize, usize>,
    done: Comparison,
}

impl Page<'_> {
    /// Passage `at` of the older text, which is not here any more.
    fn gone(&mut self, at: usize) {
        let Some(unit) = self.old.get(at) else {
            return;
        };
        let here = self.done.passages.len();
        let place = self.away.get_mut(&at);
        let moved = place.is_some();
        if let Some(place) = place {
            *place = here;
        }
        self.done.passages.push(Passage {
            kind: unit.kind,
            kind_was: None,
            change: if moved {
                Change::MovedAway(0)
            } else {
                Change::Removed
            },
            runs: if moved {
                Vec::new()
            } else {
                runs::all(&unit.tokens, Side::Old)
            },
            was: Some(Span::of(&unit.span)),
            now: None,
        });
    }

    /// Passage `at` of the newer text, which was not here before.
    fn came(&mut self, at: usize, budget: &mut Budget) {
        if let Some(pair) = self.moved.get(&at).copied() {
            let from = pair.old.start;
            self.both(pair, Change::MovedHere(from), budget);
            return;
        }
        let Some(unit) = self.new.get(at) else {
            return;
        };
        self.done.passages.push(Passage {
            kind: unit.kind,
            kind_was: None,
            change: Change::Added,
            runs: runs::all(&unit.tokens, Side::New),
            was: None,
            now: Some(Span::of(&unit.span)),
        });
    }

    /// A passage both texts have; `change` if its words are the same.
    fn both(&mut self, pair: &Pair, change: Change, budget: &mut Budget) {
        let before = self.old.get(pair.old.clone()).unwrap_or_default();
        let after = self.new.get(pair.new.clone()).unwrap_or_default();
        let (Some(first), Some(now)) = (before.first(), after.first()) else {
            return;
        };
        let same = matches!((before, after), ([one], [other]) if one.name == other.name);
        let (from, to) = (joined(before), joined(after));
        let runs = if same {
            let texts = |tokens: &[Token]| -> Vec<String> {
                tokens.iter().map(|token| token.text.clone()).collect()
            };
            if texts(&from) != texts(&to) {
                self.done.restyled += 1;
            }
            runs::all(&to, Side::Both)
        } else {
            runs::compared(&from, &to, budget)
        };
        self.done.passages.push(Passage {
            kind: now.kind,
            kind_was: (first.kind != now.kind).then_some(first.kind),
            change: if change == Change::Same && !same {
                Change::Reworded
            } else {
                change
            },
            runs,
            was: whole(before),
            now: whole(after),
        });
    }

    /// Replaces the numbers of moved passages in the older text by places in the comparison,
    /// now that all have theirs.
    fn link(&mut self) {
        let mut arrivals = Vec::new();
        for (index, passage) in self.done.passages.iter_mut().enumerate() {
            if let Change::MovedHere(from) = &mut passage.change {
                *from = self.away.get(from).copied().unwrap_or_default();
                arrivals.push((*from, index));
            }
        }
        for (from, to) in arrivals {
            if let Some(passage) = self.done.passages.get_mut(from) {
                passage.change = Change::MovedAway(to);
            }
        }
    }
}

/// The bytes from the first to the last of `units`.
fn whole(units: &[Unit]) -> Option<Span> {
    Some(Span {
        start: units.first()?.span.start,
        end: units.last()?.span.end,
    })
}

/// The words of `units` with a line break between two.
fn joined(units: &[Unit]) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for unit in units {
        if !out.is_empty() {
            out.push(Token::line_break());
        }
        out.extend(unit.tokens.iter().cloned());
    }
    out
}
