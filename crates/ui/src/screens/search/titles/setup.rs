//! The settings of one title search field: its limit, whether it offers a new note, which
//! hits it keeps and what it does with a choice.

use std::rc::Rc;

use wa_api::TitleHit;

use super::Choice;

/// Which hits a field may show and choose.
pub type Keep = Rc<dyn Fn(&TitleHit) -> bool>;

/// What one title search field shows and does.
pub struct Setup {
    /// Hits asked for per query.
    pub limit: u32,
    /// Whether a "Create" row may be offered.
    pub create: bool,
    /// Which hits may be shown and chosen.
    pub keep: Keep,
    /// Runs with the choice Enter made.
    pub on_choose: Rc<dyn Fn(Choice)>,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("limit", &self.limit)
            .field("create", &self.create)
            .finish_non_exhaustive()
    }
}
