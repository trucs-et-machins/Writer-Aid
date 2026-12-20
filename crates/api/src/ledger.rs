//! The setup/payoff ledger: story promises and where they are kept (ADR 0025).

use serde::{Deserialize, Serialize};
use wa_domain::{MarkId, PageId};

use crate::Call;

/// One end of a promise: a setup or payoff mark, and where it sits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEnd {
    /// The mark.
    pub mark: MarkId,
    /// Its page.
    pub page: PageId,
    /// That page's title.
    pub page_title: String,
    /// The number of its chapter in manuscript order (1 for the first), if it has one.
    pub chapter: Option<u32>,
    /// That chapter's title.
    pub chapter_title: String,
    /// The passage as it was marked.
    pub quote: String,
    /// The mark's note: a setup's label, a payoff's optional note.
    pub note: String,
    /// Where the passage is now; `None` if it can no longer be found (detached).
    pub at: Option<u32>,
    /// A version sync kept as another mark.
    pub conflict: bool,
}

/// A setup and every payoff naming it; paid off once it has one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerSetup {
    /// The setup.
    pub setup: LedgerEnd,
    /// Its payoffs, in manuscript order.
    pub payoffs: Vec<LedgerEnd>,
}

/// The whole ledger, each list in manuscript order, then other pages by title. Marks on
/// pages in the trash are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    /// Setups with at least one payoff.
    pub paid: Vec<LedgerSetup>,
    /// Setups still waiting for a payoff.
    pub open: Vec<LedgerSetup>,
    /// Payoffs whose setup is gone or in the trash.
    pub orphans: Vec<LedgerEnd>,
}

/// Asks for the ledger.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListLedger;

impl Call for ListLedger {
    const NAME: &'static str = "ledger.list";
    type Reply = Ledger;
}
