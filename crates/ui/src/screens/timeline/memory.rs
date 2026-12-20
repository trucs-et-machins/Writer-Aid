//! The timeline's view, remembered on this device while the vault stays open.
//!
//! List or visual, how blocks are coloured, the order and hiding of character lanes, the zoom.
//! In memory only (it names pages), forgotten when the vault locks.

use std::cell::RefCell;

use wa_domain::PageId;

use super::visual::axis::Span;

/// Which timeline the binder bar opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Dated pages as a list.
    #[default]
    List,
    /// Story time as an axis with lanes.
    Visual,
}

/// What a block's colour follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colour {
    /// Its chapter.
    #[default]
    Chapter,
    /// Its part.
    Part,
}

/// What is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// List or visual.
    pub mode: Mode,
    /// Chapter or part colours.
    pub colour: Colour,
    /// Characters in the order the writer put them (the rest follow).
    pub order: Vec<PageId>,
    /// Characters whose lanes are hidden.
    pub hidden: Vec<PageId>,
    /// The character shown beside "All scenes" on a phone.
    pub picked: Option<PageId>,
    /// Where the visual timeline was zoomed and moved to.
    pub span: Option<Span>,
}

thread_local! {
    static MEMORY: RefCell<Kept> = RefCell::new(Kept::default());
}

/// What is kept now.
pub fn kept() -> Kept {
    MEMORY.with(|m| m.borrow().clone())
}

/// Changes what is kept.
pub fn keep(change: impl FnOnce(&mut Kept)) {
    MEMORY.with(|m| change(&mut m.borrow_mut()));
}

/// The address of the timeline last used.
pub fn last_href() -> &'static str {
    match kept().mode {
        Mode::List => "/timeline",
        Mode::Visual => "/timeline/visual",
    }
}

/// Forgets everything; called when the vault locks.
pub fn forget() {
    MEMORY.with(|m| *m.borrow_mut() = Kept::default());
}

#[cfg(test)]
mod tests {
    use super::{Mode, forget, keep, kept, last_href};

    #[test]
    fn the_last_view_is_kept_until_the_vault_locks() {
        assert_eq!(last_href(), "/timeline", "the list first");
        keep(|k| k.mode = Mode::Visual);
        assert_eq!(last_href(), "/timeline/visual", "then the last used");
        forget();
        assert_eq!(kept().mode, Mode::List, "forgotten on lock");
    }
}
