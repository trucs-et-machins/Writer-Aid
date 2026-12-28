//! Putting a cut back into its page, through the editor, so Undo works.
//!
//! The reading screen [`ask`]s and opens the page. The page screen takes that request once,
//! when it appears; nothing keeps it after that, so no refresh, lock or step back in the
//! history can insert the cut a second time.

use std::cell::RefCell;

use leptos::prelude::{Effect, Get, GetUntracked, RwSignal, Set, With};
use leptos::task::spawn_local;
use wa_api::{ApiError, CutEntry, CutSpot, ListCuts, PlaceCut};
use wa_domain::{CutId, PageId};

use super::actions::GONE;
use crate::screens::page::editor::EditorRef;
use crate::screens::page::session::PageState;
use crate::screens::search::kit::raw_param;
use crate::state::AppState;

/// How often a place is looked for while the writer goes on typing.
const TRIES: u32 = 20;

/// A cut on its way back into its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PutBack {
    /// The cut.
    pub cut: CutId,
    /// Its page.
    pub page: PageId,
    /// The passage.
    pub text: String,
}

impl PutBack {
    /// The request to put `cut` back.
    pub fn of(cut: &CutEntry) -> Self {
        Self {
            cut: cut.id,
            page: cut.page,
            text: cut.text.clone(),
        }
    }
}

thread_local! {
    static ASKED: RefCell<Option<PutBack>> = const { RefCell::new(None) };
}

/// Leaves a request for the page screen that opens next.
pub fn ask(back: PutBack) {
    ASKED.replace(Some(back));
}

/// Drops a request nobody took.
pub fn forget() {
    ASKED.take();
}

/// Whether the page asked for is on screen: `None` while it loads, `false` for another one.
fn arrived(back: &PutBack, shown: Option<PageId>, missing: bool) -> Option<bool> {
    if missing {
        return Some(false);
    }
    shown.map(|page| page == back.page)
}

/// Carries out the request left for this page screen, once its text is in the editor.
/// Leaving the page drops the request and its question.
pub fn follow(app: AppState, state: PageState, editor: EditorRef, ready: RwSignal<bool>) {
    let wanted = RwSignal::new(ASKED.take());
    preview(app, wanted);
    Effect::new(move |_| {
        let (shown, missing) = (state.id.get(), state.missing.get());
        let left = |back: &PutBack| arrived(back, shown, missing) == Some(false);
        if state.doubt.with(|doubt| doubt.as_ref().is_some_and(left)) {
            state.doubt.set(None);
        }
        if !ready.get() {
            return;
        }
        let Some(back) = wanted.get() else {
            return;
        };
        if let Some(here) = arrived(&back, shown, missing) {
            wanted.set(None);
            if here {
                insert(app, state, editor, back, false);
            }
        }
    });
}

/// What to do with the answer about a place.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// The text changed meanwhile: ask again.
    Again,
    /// The passage stands on the page already.
    There,
    /// Insert this at that byte offset.
    Insert(u32, String),
    /// The place is gone: the writer decides.
    Doubt,
}

/// Decides from the text a place was asked for (`sent`), the text on screen `now`, and the
/// answer. `at_end`: the writer agreed to the end of the page.
fn step(text: &str, sent: &str, now: &str, spot: CutSpot, at_end: bool) -> Step {
    if now != sent {
        Step::Again
    } else if now.contains(text) {
        Step::There
    } else if spot.sure || at_end {
        Step::Insert(spot.at, spot.insert)
    } else {
        Step::Doubt
    }
}

/// The text in the editor, while the page of `back` is on screen.
fn on_screen(state: PageState, editor: EditorRef, back: &PutBack) -> Option<String> {
    let shown = state.id.try_get_untracked().flatten();
    editor.text().filter(|_| shown == Some(back.page))
}

/// Looks for the place and inserts the passage there, selected; asks on the page if the
/// place is gone, unless `at_end` says the end will do.
pub fn insert(app: AppState, state: PageState, editor: EditorRef, back: PutBack, at_end: bool) {
    state.doubt.set(None);
    spawn_local(async move {
        for _try in 0..TRIES {
            let Some(body) = on_screen(state, editor, &back) else {
                return;
            };
            let call = PlaceCut { id: back.cut, body };
            let reply = app.call(&call).await;
            let Some(now) = on_screen(state, editor, &back) else {
                return;
            };
            let spot = match reply {
                Ok(spot) => spot,
                Err(ApiError::Locked) => return,
                Err(ApiError::NotFound) => return app.toasts.show(GONE),
                Err(error) => {
                    app.toasts.error(&error);
                    break;
                },
            };
            match step(&back.text, &call.body, &now, spot, at_end) {
                Step::Again => {},
                Step::There => return app.toasts.show("It is on this page already."),
                Step::Insert(at, passage) => {
                    editor.insert(at, &passage);
                    editor.focus();
                    return app.toasts.show("Put back.");
                },
                Step::Doubt => break,
            }
        }
        let _asked = state.doubt.try_set(Some(back));
    });
}

/// The demo's `?putback=n` puts the nth cut of the list back, counted from 0.
fn preview(app: AppState, wanted: RwSignal<Option<PutBack>>) {
    if !cfg!(feature = "demo") {
        return;
    }
    let search = crate::start::search();
    let Some(at) = raw_param(&search, "putback").and_then(|at| at.parse::<usize>().ok()) else {
        return;
    };
    spawn_local(async move {
        if let Ok(jar) = app.call(&ListCuts).await {
            let _asked = wanted.try_set(jar.cuts.get(at).map(PutBack::of));
        }
    });
}

#[cfg(test)]
#[path = "putback_tests.rs"]
mod tests;
