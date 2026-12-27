//! What is typed on cards and not saved yet. Pure.

use wa_domain::PageId;

/// What a card says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The title.
    pub title: String,
    /// The synopsis.
    pub synopsis: String,
}

#[derive(Clone, Debug)]
/// One card's words.
pub struct Draft {
    /// The page.
    pub id: PageId,
    /// What the card showed when it was opened, or last saved.
    pub base: Words,
    /// What it says now.
    pub now: Words,
    /// Its card is open.
    pub open: bool,
}

impl Draft {
    /// Whether it says something that is not saved.
    pub fn unsaved(&self) -> bool {
        self.now != self.base
    }
}

/// The open card, and closed ones not saved yet.
#[derive(Debug, Default)]
pub struct Drafts {
    /// Each card once.
    pub held: Vec<Draft>,
    /// A save is on its way.
    pub busy: bool,
}

impl Drafts {
    /// A card opens; answers what to show: what was typed and not saved, else `shown`.
    pub fn open(&mut self, id: PageId, shown: &Words) -> Words {
        if let Some(draft) = self.held.iter_mut().find(|draft| draft.id == id) {
            draft.open = true;
            return draft.now.clone();
        }
        self.held.push(Draft {
            id,
            base: shown.clone(),
            now: shown.clone(),
            open: true,
        });
        shown.clone()
    }

    /// The writer changed what an open card says.
    pub fn change(&mut self, id: PageId, now: Words) {
        if let Some(draft) = self.held.iter_mut().find(|draft| draft.id == id) {
            draft.now = now;
        }
    }

    /// A card closes; what is not saved stays.
    pub fn close(&mut self, id: PageId) {
        for draft in self.held.iter_mut().filter(|draft| draft.id == id) {
            draft.open = false;
        }
        self.prune();
    }

    /// Takes the first draft to save, unless a save is on its way.
    pub fn take(&mut self) -> Option<Draft> {
        let next = self.held.iter().find(|draft| draft.unsaved()).cloned();
        let next = next.filter(|_| !self.busy)?;
        self.busy = true;
        Some(next)
    }

    /// The save of `sent` came back; whether to send the next one.
    pub fn finished(&mut self, sent: &Draft, saved: bool) -> bool {
        self.busy = false;
        if saved {
            for draft in self.held.iter_mut().filter(|draft| draft.id == sent.id) {
                draft.base = sent.now.clone();
            }
            self.prune();
        }
        saved && self.held.iter().any(Draft::unsaved)
    }

    fn prune(&mut self) {
        self.held.retain(|draft| draft.open || draft.unsaved());
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::{Drafts, Words};

    fn words(synopsis: &str) -> Words {
        Words {
            title: "Arrival".to_owned(),
            synopsis: synopsis.to_owned(),
        }
    }

    fn id(n: u8) -> PageId {
        PageId::from_bytes([n; 16])
    }

    #[test]
    fn a_base_moves_only_when_its_save_succeeds() {
        let mut drafts = Drafts::default();
        assert_eq!(drafts.open(id(1), &words("old")), words("old"));
        assert!(drafts.take().is_none(), "nothing typed yet");
        drafts.change(id(1), words("a"));
        let first = drafts.take().unwrap();
        assert!(drafts.take().is_none(), "one at a time");
        drafts.change(id(1), words("ab"));
        assert!(!drafts.finished(&first, false), "waits after a failure");
        drafts.close(id(1));
        assert_eq!(drafts.open(id(1), &words("old")), words("ab"), "typed");
        let again = drafts.take().unwrap();
        assert_eq!((again.base, again.now), (words("old"), words("ab")));
    }

    #[test]
    fn typing_during_a_save_is_saved_next() {
        let mut drafts = Drafts::default();
        drafts.open(id(1), &words("old"));
        drafts.change(id(1), words("a"));
        let first = drafts.take().unwrap();
        drafts.change(id(1), words("ab"));
        assert!(drafts.finished(&first, true), "more to send");
        let second = drafts.take().unwrap();
        assert_eq!((&second.base, &second.now), (&words("a"), &words("ab")));
        assert!(!drafts.finished(&second, true), "done");
        assert_eq!(drafts.held.len(), 1, "still open");
        drafts.close(id(1));
        assert!(drafts.held.is_empty(), "forgotten");
    }
}
