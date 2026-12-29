//! Where the reader stays once a passage is brought back into the page or taken out of it.

use wa_domain::{Change, Passage, Span};

/// The place the reader stays with after a passage was acted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stay {
    /// Brought back: this passage of the snapshot, shown and labelled "Brought back".
    Back(Span),
    /// Taken out: the nearest passage before it that has a place in the snapshot, shown but not
    /// labelled. `None` when there is no such passage.
    Out(Option<Span>),
}

impl Stay {
    /// Where the reader stays after passage `index` of `passages` is acted on. `None` when the
    /// passage has no place in the snapshot and is not an added one.
    pub fn of(passages: &[Passage], index: usize) -> Option<Self> {
        let passage = passages.get(index)?;
        if matches!(passage.change, Change::Added) {
            Some(Self::Out(before(passages, index)))
        } else {
            passage.was.map(Self::Back)
        }
    }

    /// The place in the snapshot that is shown, if any.
    pub const fn spot(self) -> Option<Span> {
        match self {
            Self::Back(place) => Some(place),
            Self::Out(place) => place,
        }
    }
}

/// The place in the snapshot of the nearest passage before `index` that has one. A moved
/// passage counts where it stands now, not where it was.
fn before(passages: &[Passage], index: usize) -> Option<Span> {
    passages
        .get(..index)?
        .iter()
        .rev()
        .filter(|it| !matches!(it.change, Change::MovedAway(_)))
        .find_map(|it| it.was)
}

#[cfg(test)]
#[path = "stay_tests.rs"]
mod tests;
