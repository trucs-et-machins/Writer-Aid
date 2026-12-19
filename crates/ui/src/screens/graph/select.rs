//! What the graph points at: the page open in the side panel, and the page whose card shows
//! (the mouse rests on it, a finger held it, or the keyboard reached it). Pure state.

use wa_domain::PageId;

/// The page in the side panel and the page with a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// The page open in the side panel.
    pub open: Option<PageId>,
    /// The page the mouse rests on.
    pub hover: Option<PageId>,
    /// The page a long press or the keyboard reached.
    pub held: Option<PageId>,
}

impl Selection {
    /// A tap (or click) on a dot opens its page in the panel; on the empty stage it drops the
    /// highlight (a card, the dimming), or else closes the panel.
    pub const fn tap(&mut self, on: Option<PageId>) {
        match on {
            Some(id) => {
                self.open = Some(id);
                self.held = None;
                self.hover = None;
            },
            None if self.held.is_some() || self.hover.is_some() => {
                self.held = None;
                self.hover = None;
            },
            None => self.open = None,
        }
    }

    /// The mouse rests on a dot, or on none.
    pub const fn hover(&mut self, on: Option<PageId>) {
        self.hover = on;
    }

    /// The page the mouse rests on.
    pub const fn hovered(&self) -> Option<PageId> {
        self.hover
    }

    /// A long press or the keyboard shows a dot's card until something else happens.
    pub const fn hold(&mut self, on: Option<PageId>) {
        self.held = on;
    }

    /// Opens a page in the panel (from the keyboard, a search or a link in the panel).
    pub const fn open(&mut self, id: PageId) {
        self.tap(Some(id));
    }

    /// Escape: closes the panel, else drops the highlight (a card, the dimming). Whether
    /// anything closed.
    pub const fn escape(&mut self) -> bool {
        if self.open.take().is_some() {
            return true;
        }
        let lit = self.held.is_some() || self.hover.is_some();
        self.held = None;
        self.hover = None;
        lit
    }

    /// The page whose card shows: held first, then hovered; never the one in the panel.
    pub fn card(&self) -> Option<PageId> {
        self.held.or(self.hover).filter(|id| Some(*id) != self.open)
    }

    /// The page pointed at (held, else hovered): it and its neighbours stay bright while
    /// the rest dims.
    pub fn lit(&self) -> Option<PageId> {
        self.held.or(self.hover)
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::Selection;

    fn id(n: u8) -> PageId {
        PageId::from_bytes([n; 16])
    }

    #[test]
    fn a_tap_opens_the_panel_and_the_graph_stays() {
        let mut pick = Selection::default();
        pick.hover(Some(id(1)));
        assert_eq!(pick.card(), Some(id(1)), "hover shows the card");
        pick.tap(Some(id(1)));
        assert_eq!(pick.open, Some(id(1)), "open in the panel");
        assert_eq!(pick.card(), None, "the card gives way to the panel");
        pick.tap(Some(id(2)));
        assert_eq!(pick.open, Some(id(2)), "another dot replaces it");
        pick.hover(Some(id(2)));
        assert_eq!(pick.card(), None, "no card for the open page");
        assert_eq!(pick.lit(), Some(id(2)), "its neighbours stay lit");
        pick.hover(None);
        assert_eq!(pick.lit(), None, "the open page alone dims nothing");
    }

    #[test]
    fn the_empty_stage_drops_a_card_then_closes_the_panel() {
        let mut pick = Selection::default();
        pick.tap(Some(id(1)));
        pick.hold(Some(id(3)));
        assert_eq!(pick.card(), Some(id(3)), "a long press shows a card");
        pick.tap(None);
        assert_eq!(
            (pick.card(), pick.open),
            (None, Some(id(1))),
            "first the card"
        );
        pick.tap(None);
        assert_eq!(pick.open, None, "then the panel");
    }

    #[test]
    fn escape_closes_the_panel_then_the_highlight() {
        let mut pick = Selection::default();
        assert!(!pick.escape(), "nothing to close");
        pick.open(id(1));
        pick.hold(Some(id(2)));
        assert!(pick.escape(), "the panel");
        assert_eq!(pick.lit(), Some(id(2)), "the highlight stays");
        assert!(pick.escape(), "then the highlight");
        assert_eq!(pick, Selection::default(), "all closed");
    }

    #[test]
    fn the_empty_stage_clears_a_lingering_hover() {
        let mut pick = Selection::default();
        pick.hover(Some(id(4)));
        pick.tap(None);
        assert_eq!(pick.lit(), None, "nothing dims");
    }
}
