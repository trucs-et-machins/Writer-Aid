//! Editing a pin on the map: what the screen is doing (placing, moving, a form open), the points
//! on the picture, and the calls that save, move, remove and bring back a pin.
//!
//! Every save or removal calls `changes::bump()`, so the open map reads the pins again. A
//! refusal is said calmly; a conflict reloads the map and never overwrites what is held.

use leptos::prelude::{Callback, Get, GetUntracked, RwSignal, Set, StoredValue, With};
use wa_api::{OldDevice, PinDraft, PinSave};
use wa_domain::PinId;

use super::form::Form;

mod calls;
mod geometry;
mod input;

pub use self::calls::{drop_pending, remove, resend_anyway, restore, save};
pub use self::geometry::{
    TAP_SLACK, dragged, from_stage, held, layout_of, middle, middle_of, nudged, on_picture,
    on_stage, view_draft,
};
pub use self::input::{key, tap};

/// The largest coordinate a pin holds: the picture's full width or height (ADR 0029).
pub const MAX: u32 = 10_000;
/// How far an arrow key moves a point, in picture units (one per cent).
pub const STEP: u32 = 100;

/// What a press and a save are waiting on: the question for older devices and the grab.
#[derive(Clone, Debug, Default)]
pub struct Scratch {
    /// The save the question is about.
    pub pending: Option<Pending>,
    /// Whether the press in progress grabs the pin being moved.
    pub grab: bool,
}

/// What the map is doing with taps, drags and keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Looking: taps open pins, drags pan the picture.
    Still,
    /// Choosing where a new pin goes: a tap or Enter places it at the cross.
    Placing,
    /// Moving a pin to the point `Editing::at`; the pin and the draft it was when the move began.
    Moving(PinId, PinDraft),
}

/// Why a save was not done: a conflict, or words to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The pin changed on another device; the map is read again.
    Conflict,
    /// Calm words for the writer.
    Words(String),
}

/// A save waiting for the writer to accept older devices.
#[derive(Clone, Debug)]
pub struct Pending {
    /// The call to send again with `anyway` set.
    pub call: PinSave,
    /// Runs when the save is done.
    pub done: Callback<()>,
    /// Runs when the save is refused.
    pub refused: Callback<Refused>,
}

/// The editing signals of one map. Cheap to copy.
#[derive(Clone, Copy, Debug)]
pub struct Editing {
    /// What the map is doing.
    pub mode: RwSignal<Mode>,
    /// The point the cross or a moved pin is at, in picture units; `None` while the cross has not
    /// been moved, so it sits in the middle of the view.
    pub at: RwSignal<Option<(u32, u32)>>,
    /// The pin form: what it edits and what is typed.
    pub form: RwSignal<Form>,
    /// Whether the pin form is open.
    pub form_open: RwSignal<bool>,
    /// The devices the older-devices question names.
    pub older: RwSignal<Vec<OldDevice>>,
    /// Whether the older-devices question is open.
    pub older_open: RwSignal<bool>,
    /// The save the question is about, and whether the press in progress grabs the pin moved.
    pub pending: StoredValue<Scratch>,
    /// A pin to bring into view and open, asked by a list row or `?show=`.
    pub centre: RwSignal<Option<PinId>>,
    /// Whether a save, move, removal or choice is on its way: a second press does nothing.
    pub busy: RwSignal<bool>,
    /// Whether the last tap while placing or moving missed the picture, so the bar says so.
    pub missed: RwSignal<bool>,
    /// The pins that share the open pin's spot on screen, in order (the open pin included).
    pub together: RwSignal<Vec<PinId>>,
}

impl Editing {
    /// Nothing is being edited.
    pub fn new() -> Self {
        Self {
            mode: RwSignal::new(Mode::Still),
            at: RwSignal::new(None),
            form: RwSignal::new(Form::default()),
            form_open: RwSignal::new(false),
            older: RwSignal::new(Vec::new()),
            older_open: RwSignal::new(false),
            pending: StoredValue::new(Scratch::default()),
            centre: RwSignal::new(None),
            busy: RwSignal::new(false),
            missed: RwSignal::new(false),
            together: RwSignal::new(Vec::new()),
        }
    }

    /// The pin being moved, if any (tracked).
    pub fn moving_id(self) -> Option<PinId> {
        self.mode.with(|mode| match mode {
            Mode::Moving(id, _) => Some(*id),
            Mode::Still | Mode::Placing => None,
        })
    }

    /// The point a provisional pin is drawn at (tracked): a moved pin, or a new pin's form.
    pub fn draft_point(self) -> Option<(u32, u32)> {
        match self.mode.get() {
            Mode::Moving(..) => Some(self.at.get().unwrap_or((MAX / 2, MAX / 2))),
            Mode::Placing => None,
            Mode::Still => self
                .form_open
                .get()
                .then(|| {
                    self.form
                        .with(|form| (form.id.is_none()).then_some((form.x, form.y)))
                })
                .flatten(),
        }
    }

    /// Takes the busy mark for a call; false when a call is already on its way. Undo may run after
    /// the map was left and its signals are gone: nothing else can be on its way then.
    pub fn claim(self) -> bool {
        if self.busy.try_get_untracked().unwrap_or(false) {
            return false;
        }
        let _gone: Option<bool> = self.busy.try_set(true);
        true
    }

    /// Clears the busy mark once the call has answered, or the question was dropped.
    pub fn release(self) {
        let _gone: Option<bool> = self.busy.try_set(false);
    }

    /// Back to looking: no placing, no moving.
    pub fn stop(self) {
        self.missed.set(false);
        self.mode.set(Mode::Still);
    }
}

impl Default for Editing {
    fn default() -> Self {
        Self::new()
    }
}
