//! Synthetic story promises for the demo (ADR 0025): two setups paid off, two still open
//! (one in the last chapter), and a payoff whose setup was deleted.

use wa_api::ApiError;
use wa_domain::{Anchor, Extra, Mark, MarkKind, MarkRecord, MarkTombstone, Page, Timestamp};

use super::{demo_page_id, stable_id};
use crate::ctx::Ctx;

/// Mark number, page key, quoted passage, kind, note (a setup's label), setup it pays off.
type Row = (
    u8,
    &'static str,
    &'static str,
    MarkKind,
    &'static str,
    Option<u8>,
);

const SETUP: MarkKind = MarkKind::Setup;
const PAYOFF: MarkKind = MarkKind::Payoff;

/// The setup deleted before the demo starts; only its marker is left.
const DELETED: u8 = 29;

const ROWS: [Row; 7] = [
    (
        20,
        "s_rules",
        "the glass is not a witness",
        SETUP,
        "The glass is no witness",
        None,
    ),
    (
        21,
        "s_answer",
        "has the glass learned to borrow?",
        PAYOFF,
        "",
        Some(20),
    ),
    (
        22,
        "s_ledger",
        "a ledger open to the last entry",
        SETUP,
        "The open ledger",
        None,
    ),
    (
        23,
        "s_light",
        "older than the ledger's handwriting suggested",
        PAYOFF,
        "",
        Some(22),
    ),
    (
        24,
        "s_tide",
        "He has not decided which memory he gave.",
        SETUP,
        "Corvin's memory",
        None,
    ),
    (
        25,
        "s_fifth",
        "It must be short, and it must hurt.",
        SETUP,
        "The fifth rule's cost",
        None,
    ),
    (
        26,
        "s_flats",
        "every footprint holds a small slice of sky",
        PAYOFF,
        "Mirror motif",
        Some(DELETED),
    ),
];

/// Writes the demo's setups and payoffs on `pages` through the store.
pub(super) fn write(cx: &mut Ctx<'_>, pages: &[Page]) -> Result<(), ApiError> {
    for (number, key, quote, kind, note, pays_off) in ROWS {
        let page = demo_page_id(key);
        let Some(body) = pages.iter().find(|it| it.id == page).map(|it| &it.body) else {
            continue;
        };
        let Some(anchor) = body
            .find(quote)
            .and_then(|start| Anchor::around(body, start..start + quote.len()))
        else {
            continue;
        };
        let made =
            Timestamp::from_millis(cx.now.millis().saturating_sub(i64::from(number) * 60_000));
        let mark = Mark {
            id: stable_id(&format!("mark:{number}")),
            page,
            kind,
            note: note.to_owned(),
            anchor,
            created: made,
            updated: made,
            done: None,
            conflict: false,
            pays_off: pays_off.map(|setup| stable_id(&format!("mark:{setup}"))),
            extra: Extra::new(),
        };
        cx.put_mark(MarkRecord::Live(Box::new(mark)))?;
    }
    let gone = MarkTombstone {
        id: stable_id(&format!("mark:{DELETED}")),
        page: demo_page_id("s_pane"),
        deleted: cx.now,
        extra: Extra::new(),
    };
    cx.put_mark(MarkRecord::Gone(Box::new(gone)))
}
