//! The pin form: the page a pin points at and its label, as the writer types them. When Save
//! may go on, and what it sends, are pure here so they are tested.

pub mod dialog;

use wa_api::{PinDraft, PinSave};
use wa_domain::{LABEL_MAX, PageId, PinId};

use super::words_edit::{LABEL_OVER, NO_PAGE_YET, PAGE_HINT};

/// Labels from this many characters on show their count.
const COUNT_FROM: usize = 60;

/// What stops a form from being saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No page is chosen yet.
    NoPage,
    /// The label is over the limit.
    LongLabel,
}

/// The pin form: what it edits, and what the writer has typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// The pin being changed; none for a new pin.
    pub id: Option<PinId>,
    /// The pin as the writer saw it, sent with a change.
    pub base: Option<PinDraft>,
    /// Horizontal position, in picture units.
    pub x: u32,
    /// Vertical position, in picture units.
    pub y: u32,
    /// The page the pin points at.
    pub page: Option<PageId>,
    /// The label as typed.
    pub label: String,
    /// What the last refusal said; empty when none.
    pub note: String,
    /// The pin changed on another device: the next read replaces the base.
    pub stale: bool,
    /// Save was pressed while a problem stopped it: only then is the problem said in red.
    pub tried: bool,
}

/// What the form says under its fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    /// Calm help, in the normal colour.
    Neutral(String),
    /// A problem the writer has been told about, in red.
    Error(String),
}

impl Form {
    /// A new pin at `x`, `y`, with nothing chosen yet.
    pub fn new_at(x: u32, y: u32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }

    /// The label, if the writer changed it since the form opened.
    pub fn unsent(&self) -> Option<String> {
        let before = self.base.as_ref().map_or("", |base| base.label.as_str());
        crate::state::lock::changed(&self.label, before)
    }

    /// The form that changes the pin `id`, which was `base`.
    pub fn editing(id: PinId, base: PinDraft) -> Self {
        Self {
            id: Some(id),
            x: base.x,
            y: base.y,
            page: Some(base.page),
            label: base.label.clone(),
            base: Some(base),
            ..Self::default()
        }
    }

    /// What stops a save, if anything.
    pub fn problem(&self) -> Option<Problem> {
        if self.page.is_none() {
            Some(Problem::NoPage)
        } else if over_limit(&self.label) {
            Some(Problem::LongLabel)
        } else {
            None
        }
    }

    /// The pin as the form says it, on `map`; none while a save is not possible.
    pub fn draft(&self, map: PageId) -> Option<PinDraft> {
        if self.problem().is_some() {
            return None;
        }
        Some(PinDraft {
            map,
            page: self.page?,
            x: self.x,
            y: self.y,
            label: self.label.trim().to_owned(),
        })
    }

    /// The call that saves the form on `map`; `anyway` accepts older devices.
    pub fn call(&self, map: PageId, anyway: bool) -> Option<PinSave> {
        Some(PinSave {
            id: self.id,
            base: self.base.clone(),
            draft: self.draft(map)?,
            anyway,
        })
    }
}

impl Hint {
    /// The sentence, whichever its tone.
    pub fn text(&self) -> &str {
        match self {
            Self::Neutral(text) | Self::Error(text) => text,
        }
    }
}

/// The line under the form: a refusal from the save, else the problem (red only once Save was
/// pressed without a page, or for a label over the limit), else neutral help. `None` when all is fine.
pub fn hint(form: &Form) -> Option<Hint> {
    if !form.note.is_empty() {
        return Some(Hint::Error(form.note.clone()));
    }
    match form.problem() {
        Some(Problem::LongLabel) => Some(Hint::Error(LABEL_OVER.to_owned())),
        Some(Problem::NoPage) if form.tried => Some(Hint::Error(NO_PAGE_YET.to_owned())),
        Some(Problem::NoPage) => Some(Hint::Neutral(PAGE_HINT.to_owned())),
        None => None,
    }
}

/// Whether a label is longer than a pin may hold.
pub fn over_limit(label: &str) -> bool {
    label.chars().count() > LABEL_MAX
}

/// The character count to show under a label, once it is near the limit.
pub fn count_shown(label: &str) -> Option<usize> {
    let count = label.chars().count();
    (count >= COUNT_FROM).then_some(count)
}

#[cfg(test)]
mod tests {
    use wa_api::PinDraft;
    use wa_domain::{Id, PageId, PinId};

    use super::{Form, Hint, Problem, count_shown, hint, over_limit};

    fn page(byte: u8) -> PageId {
        Id::from_bytes([byte; 16])
    }

    fn draft() -> PinDraft {
        PinDraft {
            map: page(1),
            page: page(2),
            x: 10,
            y: 20,
            label: "Door".to_owned(),
        }
    }

    #[test]
    fn a_new_pin_needs_a_page() {
        let mut form = Form::new_at(5, 6);
        assert_eq!(form.problem(), Some(Problem::NoPage));
        assert!(form.call(page(1), false).is_none());
        form.page = Some(page(2));
        assert_eq!(form.problem(), None);
        let call = form.call(page(1), false).expect("a call");
        assert_eq!((call.draft.x, call.draft.y), (5, 6));
        assert!(call.id.is_none() && call.base.is_none());
    }

    #[test]
    fn a_label_over_the_limit_blocks_the_save_but_keeps_the_text() {
        let mut form = Form::editing(Id::from_bytes([3; 16]), draft());
        form.label = "a".repeat(81);
        assert_eq!(form.problem(), Some(Problem::LongLabel));
        assert_eq!(form.label.chars().count(), 81, "typed text stays");
        form.label = "a".repeat(80);
        assert_eq!(form.problem(), None);
    }

    #[test]
    fn a_change_sends_the_base_and_the_typed_label_trimmed() {
        let id: PinId = Id::from_bytes([3; 16]);
        let mut form = Form::editing(id, draft());
        form.label = "  Gate  ".to_owned();
        let call = form.call(page(1), true).expect("a call");
        assert_eq!(call.id, Some(id));
        assert_eq!(call.base, Some(draft()));
        assert_eq!(call.draft.label, "Gate");
        assert!(call.anyway);
    }

    #[test]
    fn nothing_is_red_until_save_was_pressed_without_a_page() {
        let mut form = Form::new_at(1, 1);
        assert!(matches!(hint(&form), Some(Hint::Neutral(_))));
        form.tried = true;
        assert!(matches!(hint(&form), Some(Hint::Error(_))));
        form.page = Some(page(2));
        assert_eq!(hint(&form), None);
    }

    #[test]
    fn a_long_label_is_red_at_once_and_a_refusal_wins() {
        let mut form = Form::editing(Id::from_bytes([3; 16]), draft());
        form.label = "a".repeat(81);
        assert!(matches!(hint(&form), Some(Hint::Error(_))));
        form.note = "Refused".to_owned();
        assert_eq!(hint(&form), Some(Hint::Error("Refused".to_owned())));
    }

    #[test]
    fn the_counter_shows_from_sixty_characters() {
        assert_eq!(count_shown(&"a".repeat(59)), None);
        assert_eq!(count_shown(&"a".repeat(60)), Some(60));
        assert!(!over_limit(&"é".repeat(80)), "characters, not bytes");
    }
}
