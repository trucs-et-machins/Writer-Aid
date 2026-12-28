//! Bringing a passage back into the page, and taking that back.

use leptos::prelude::{
    Callback, GetValue as _, RwSignal, StoredValue, Update, UpdateValue as _, With,
    WithUntracked as _,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, BringBack, Saved, SnapshotCompared, UndoBringBack};
use wa_domain::Span;

use super::pick::Picked;
use crate::screens::cuts::news;
use crate::screens::page::changes::{self, Show};
use crate::screens::page::saver;
use crate::state::AppState;

/// Shown when the page has changes that could not be saved, so it was left alone.
const UNSAVED: &str = "Nothing was changed: some of your writing on this page is not saved yet.";
/// Shown when the page is not the one on screen any more.
const CHANGED: &str =
    "This page changed in the meantime, so it was left alone. Here is how it differs now.";
/// Shown when an undo would drop something newer.
const NOT_UNDONE: &str = "Not undone: the page changed since.";

/// What was brought back on this screen, newest last, to take back one by one. Held in memory
/// while the screen is open.
#[derive(Clone, Copy, Debug)]
pub struct Done(
    RwSignal<Vec<(Span, UndoBringBack)>>,
    /// The passage of the snapshot to show once the new comparison is drawn.
    StoredValue<Option<Span>>,
);

impl Done {
    /// Nothing yet; owned by the calling component.
    pub fn new() -> Self {
        Self(RwSignal::new(Vec::new()), StoredValue::new(None))
    }

    /// Where the passages brought back stand in the snapshot (tracked).
    pub fn places(self) -> Vec<Span> {
        self.0
            .with(|done| done.iter().map(|(place, _)| *place).collect())
    }

    /// Whether there is something to take back (tracked).
    pub fn any(self) -> bool {
        self.0.with(|done| !done.is_empty())
    }

    /// Forgets all of it: another snapshot is on screen.
    pub fn clear(self) {
        self.0.update(Vec::clear);
    }

    /// The passage just brought back or taken back, once: the reader stays with it.
    pub fn take_shown(self) -> Option<Span> {
        self.1.try_update_value(Option::take).flatten()
    }

    /// Takes the newest one back.
    pub fn undo_last(self, app: AppState) {
        if let Some((_, last)) = self.0.with_untracked(|done| done.last().cloned()) {
            undo(app, self, last);
        }
    }

    /// Takes `undone` off the list. One refused stays while newer ones wait on top of it: once
    /// they are taken back, it fits again.
    fn forget(self, undone: &UndoBringBack, worked: bool) {
        let newest = self
            .0
            .try_with_untracked(|all| all.last().is_some_and(|it| it.1 == *undone));
        if !worked && newest != Some(true) {
            return;
        }
        let _gone = self.0.try_with_untracked(|done| {
            let place = done
                .iter()
                .find(|(_, it)| it == undone)
                .map(|(place, _)| *place);
            self.1.try_update_value(|shown| *shown = place)
        });
        self.0
            .try_update(|done| done.retain(|(_, it)| it != undone));
    }
}

impl Default for Done {
    fn default() -> Self {
        Self::new()
    }
}

/// Brings passage `index` of what is on screen back into the page.
pub fn bring_back(
    app: AppState,
    done: Done,
    picked: Picked,
    found: &SnapshotCompared,
    index: usize,
) {
    let Some(place) = found.text.passages.get(index).and_then(|it| it.was) else {
        return;
    };
    let call = BringBack {
        page: picked.page,
        snapshot: picked.snapshot,
        passage: index,
        seen: found.seen.clone(),
    };
    run(app, call.page, CHANGED, async move {
        let made = app.call(&call).await?;
        let last = made.undo.clone();
        let _shown = done.1.try_update_value(|shown| *shown = Some(place));
        let _gone = done.0.try_update(|all| all.push((place, made.undo)));
        let back = Callback::new(move |()| undo(app, done, last.clone()));
        app.toasts
            .with_action("Brought back into the page.", "Undo", back);
        Ok(made.saved)
    });
}

/// Puts the page back as it was before a passage was brought back.
fn undo(app: AppState, done: Done, last: UndoBringBack) {
    run(app, last.page, NOT_UNDONE, async move {
        let saved = app.call(&last).await;
        if matches!(saved, Ok(_) | Err(ApiError::Conflict)) {
            done.forget(&last, saved.is_ok());
        }
        let saved = saved?;
        app.toasts.show("Back as it was");
        Ok(saved)
    });
}

/// Saves what waits, then runs `act` unless a change of `page` could not be saved. Lists, this
/// screen and a page on screen follow. `conflict` is said when the page was not as expected.
fn run(
    app: AppState,
    page: wa_domain::PageId,
    conflict: &'static str,
    act: impl Future<Output = Result<Saved, ApiError>> + 'static,
) {
    if changes::is_busy() {
        return;
    }
    changes::set_busy(true);
    spawn_local(async move {
        if let Some(flush) = app.before_lock.try_get_value().flatten() {
            flush().await;
        }
        saver::settled().await;
        if saver::unsaved(page) {
            app.toasts.show(UNSAVED);
        } else {
            match act.await {
                Ok(saved) => {
                    news::heard(app, saved.cut);
                    app.refresh_sync();
                    changes::ask_show(Show {
                        leave: None,
                        to: page,
                        at: None,
                    });
                },
                Err(ApiError::Conflict) => app.toasts.show(conflict),
                Err(error) => app.toasts.error(&error),
            }
            changes::bump();
        }
        changes::set_busy(false);
    });
}
