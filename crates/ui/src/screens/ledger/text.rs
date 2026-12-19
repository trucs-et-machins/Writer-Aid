//! Words and addresses of the ledger screen: pure, so they are tested natively.

use wa_api::{Ledger, LedgerEnd};

use crate::screens::search::kit::{page_at, page_href};

/// "2 open · 1 paid off · 1 without a setup"; `None` when the ledger is empty.
pub fn counts(ledger: &Ledger) -> Option<String> {
    let parts: Vec<String> = [
        (ledger.open.len(), "open"),
        (ledger.paid.len(), "paid off"),
        (ledger.orphans.len(), "without a setup"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, words)| format!("{count} {words}"))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// Where an end is: "Ch. 2 · Title", the title alone outside chapters or on the chapter
/// page itself; and what is wrong with it, if anything.
pub fn where_it_is(end: &LedgerEnd) -> (String, Option<&'static str>) {
    let place = match end.chapter {
        Some(number) if end.chapter_title != end.page_title => {
            format!("Ch. {number} · {}", end.page_title)
        },
        Some(number) => format!("Ch. {number}"),
        None => end.page_title.clone(),
    };
    let warning = match (end.conflict, end.at) {
        (true, _) => Some("Kept from a sync conflict"),
        (false, None) => Some("Text changed: passage not found"),
        (false, Some(_)) => None,
    };
    (place, warning)
}

/// The editor at the end's passage, or its page when the passage is lost.
pub fn end_href(end: &LedgerEnd) -> String {
    end.at
        .map_or_else(|| page_href(end.page), |at| page_at(end.page, at))
}

#[cfg(test)]
mod tests;
