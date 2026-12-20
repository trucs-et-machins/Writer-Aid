//! Story promises (ADR 0025): setups still open in the last fifth of the manuscript, where
//! little story is left to pay them off, and payoffs whose setup is gone or in the trash.

use wa_api::{Finding, FindingKind, LedgerEnd};

use super::Scan;
use crate::backlinks::excerpt;
use crate::calls::ledger::{self, Places};
use crate::state::State;

/// Open setups planted late, then orphan payoffs, each in ledger order.
pub(super) fn promises(scan: &Scan<'_>) -> Vec<Finding> {
    let state = scan.state;
    let places = Places::of(state);
    let total = places.order.len();
    let late = |end: &&LedgerEnd| {
        places
            .order
            .get(&end.page)
            .is_some_and(|place| place * 5 >= total * 4)
    };
    let found = ledger::list(state);
    let open = found.open.into_iter().map(|row| row.setup);
    let open = open.filter(|end| late(&end));
    let mut all: Vec<Finding> = open
        .filter_map(|end| one(state, FindingKind::OpenSetup, &end))
        .collect();
    all.extend(
        found
            .orphans
            .iter()
            .filter_map(|end| one(state, FindingKind::OrphanPayoff, end)),
    );
    all
}

fn one(state: &State, kind: FindingKind, end: &LedgerEnd) -> Option<Finding> {
    let page = state.pages.get(&end.page)?;
    let rule = if kind == FindingKind::OpenSetup {
        "setup"
    } else {
        "payoff"
    };
    let mut found = super::finding(state, kind, page, format!("{rule}:{}", end.mark));
    found.at = end.at;
    found.name.clone_from(&end.note);
    found.excerpt = end.at.and_then(|at| {
        let start = usize::try_from(at).ok()?;
        Some(excerpt(state, &page.body, start, start + end.quote.len()))
    });
    Some(found)
}
