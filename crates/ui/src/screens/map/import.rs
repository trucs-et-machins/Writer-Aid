//! Adding and changing a map's picture: pick, import, then set it on the map (ADR 0027, ADR 0028).
//!
//! The flow keeps the token of a pick and the id of an import not yet set, and discards an import
//! the map does not use: a dialog closed, the screen left, the app locked.

pub mod dialog;
pub mod flow;
pub mod preview;
pub mod step;
pub mod words;

use std::rc::Rc;

use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, LocalStorage, RwSignal, Set, SetValue, StoredValue,
    UpdateValue, With, WithUntracked, WithValue, on_cleanup,
};
use leptos::task::spawn_local;
use wa_api::{DiscardImage, DropImage};
use wa_domain::ImageId;

use self::step::Step;
use super::state::{Loaded, MapState};
use crate::state::AppState;

pub use dialog::ImportDialog;

/// The state of one map's picture changes: the dialog, the busy mark, and what is held.
#[derive(Clone, Copy, Debug)]
pub struct ImportFlow {
    /// The app's shared handles, kept behind a handle so the flow stays small to copy.
    pub app_handle: StoredValue<AppState, LocalStorage>,
    /// The map whose picture changes.
    pub state: MapState,
    /// What the dialog shows.
    pub step: RwSignal<Step>,
    /// Whether the dialog is open.
    pub open: RwSignal<bool>,
    /// Whether the older-devices question is open.
    pub older: RwSignal<bool>,
    /// True while a pick or an import runs: a second press does nothing.
    pub busy: RwSignal<bool>,
    /// What the flow holds between its calls.
    pub hold: StoredValue<Hold>,
}

/// What a flow holds between its calls. Small, so the flow stays cheap to copy.
#[derive(Clone, Debug, Default)]
pub struct Hold {
    /// The picture the map is changed from; none when the map has none.
    pub base: Option<ImageId>,
    /// Counts the flows begun, so a reply for an earlier flow is dropped.
    pub generation: u32,
    /// The token the older-devices question keeps for "Add the picture anyway".
    pub token: Option<String>,
    /// The picture imported and not set on the map yet.
    pub pending: Option<ImageId>,
}

/// The picture the map shows, once it is read.
pub fn current_picture(state: MapState) -> Option<ImageId> {
    state.loaded.with_untracked(|loaded| match loaded {
        Loaded::Found(view) => view.picture.map(|picture| picture.id),
        Loaded::Waiting | Loaded::Missing => None,
    })
}

impl ImportFlow {
    /// A flow with nothing open. A `?import=` preview opens its state at once.
    pub fn new(app: AppState, state: MapState) -> Self {
        let flow = Self {
            app_handle: StoredValue::new_local(app),
            state,
            step: RwSignal::new(Step::Closed),
            open: RwSignal::new(false),
            older: RwSignal::new(false),
            busy: RwSignal::new(false),
            hold: StoredValue::new(Hold::default()),
        };
        flow.watch();
        if let Some(step) = preview::asked() {
            flow.preview_when_read(step);
        }
        flow
    }

    /// Shows a preview step once the map is read, so its change starts from the map's picture.
    fn preview_when_read(self, step: Step) {
        Effect::new(move |opened: Option<bool>| {
            if opened == Some(true) {
                return true;
            }
            let read = self
                .state
                .loaded
                .with(|loaded| matches!(loaded, Loaded::Found(_)));
            if read {
                self.set_base(current_picture(self.state));
                if matches!(step, Step::Older(_)) {
                    self.hold_token(preview::PREVIEW_TOKEN.to_owned());
                }
                self.show(step.clone());
            }
            read
        });
    }

    /// Closes the dialog when the writer dismisses it; the older-devices question drops its pick.
    fn watch(self) {
        Effect::new(move |_| {
            if !self.open.get() && self.step.get_untracked().in_dialog() {
                self.cancel();
            }
        });
        Effect::new(move |_| {
            self.older.set(matches!(self.step.get(), Step::Older(_)));
        });
        Effect::new(move |_| {
            if !self.older.get() && matches!(self.step.get_untracked(), Step::Older(_)) {
                self.cancel();
            }
        });
    }

    /// The picture the map is changed from.
    pub fn base(self) -> Option<ImageId> {
        self.hold.with_value(|hold| hold.base)
    }

    /// Sets the picture the map is changed from.
    pub fn set_base(self, base: Option<ImageId>) {
        self.hold.update_value(|hold| hold.base = base);
    }

    /// Takes the held token of the older-devices question, if any.
    pub fn take_token(self) -> Option<String> {
        self.hold
            .try_update_value(|hold| hold.token.take())
            .flatten()
    }

    /// Keeps the token for "Add the picture anyway".
    pub fn hold_token(self, token: String) {
        self.hold.update_value(|hold| hold.token = Some(token));
    }

    /// Sets the picture imported and not yet set on the map.
    pub fn set_pending(self, pending: Option<ImageId>) {
        self.hold.update_value(|hold| hold.pending = pending);
    }

    /// Takes the picture imported and not yet set on the map.
    pub fn take_pending(self) -> Option<ImageId> {
        self.hold
            .try_update_value(|hold| hold.pending.take())
            .flatten()
    }

    /// The app's shared handles.
    pub fn app(self) -> AppState {
        self.app_handle.get_value()
    }

    /// Hooks the flow into the app: the lock discards a pending import, leaving the screen
    /// drops what is held.
    pub fn install(self) {
        let app = self.app();
        app.before_lock.set_value(Some(Rc::new(move || {
            let pending = self.take_pending();
            Box::pin(async move {
                if let Some(id) = pending {
                    let _answered = app.call(&DiscardImage { id }).await;
                }
            })
        })));
        on_cleanup(move || {
            self.leave();
            app.before_lock.set_value(None);
        });
    }

    /// Starts from "Add a picture": the picker opens at once.
    pub fn start(self, base: Option<ImageId>) {
        self.set_base(base);
        flow::choose(self);
    }

    /// Opens the change note first ("Change picture"), then the picker.
    pub fn ask(self, base: Option<ImageId>) {
        self.set_base(base);
        self.show(Step::Ask);
    }

    /// Shows `step` in the dialog (or in the older-devices question).
    pub fn show(self, step: Step) {
        self.busy.set(matches!(step, Step::Preparing));
        self.open.set(step.in_dialog());
        self.step.set(step);
    }

    /// Drops what the flow holds and makes every reply still on its way stale.
    pub fn cancel(self) {
        self.hold
            .update_value(|hold| hold.generation = hold.generation.wrapping_add(1));
        if self.take_token().is_some() {
            drop_pick(self.app());
        }
        self.show(Step::Closed);
    }

    /// The screen is left: cancel, and discard an import the map never took.
    fn leave(self) {
        self.cancel();
        if let Some(id) = self.take_pending() {
            discard(self.app(), id);
        }
    }

    /// Whether the flow stamped `mine` is still the open one.
    pub fn is_current(self, mine: u32) -> bool {
        self.hold.try_get_value().map(|hold| hold.generation) == Some(mine)
    }

    /// The stamp a reply must still match.
    pub fn stamp(self) -> u32 {
        self.hold.with_value(|hold| hold.generation)
    }
}

/// Discards an unused import; a failure leaves it as waste, which the next purge may take.
pub fn discard(app: AppState, id: ImageId) {
    spawn_local(async move {
        let _answered = app.call(&DiscardImage { id }).await;
    });
}

/// Drops the held pick; nothing to say if it fails, the backend drops picks on lock anyway.
fn drop_pick(app: AppState) {
    spawn_local(async move {
        let _dropped = app.call(&DropImage).await;
    });
}
