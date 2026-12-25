//! Renaming a map: a small dialog, opened from its title or the map options.
//!
//! The title goes out with `page.save_details` over the details read just before, so a newer
//! title on another device is never overwritten: a clash keeps that version as a conflict copy,
//! as page details do. A title still typed when the vault locks or the screen goes is saved first.

use std::rc::Rc;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, GetValue, IntoView, OnAttribute,
    PropAttribute, RwSignal, Set, SetValue, StoredValue, WithUntracked, WithValue, component,
    event_target_value, on_cleanup, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, EditableMeta, GetPage, SaveMeta};
use wa_domain::PageId;

use super::state::{Loaded, MapState};
use super::words::{NAME_LABEL, RENAME_MAP};
use super::words_edit::{CANCEL, SAVE};
use crate::backend::LocalFuture;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::screens::page::changes;
use crate::state::{AppState, BeforeLock, use_app};

/// The rename dialog's signals: whether it is open, and the title as typed.
#[derive(Clone, Copy, Debug)]
pub struct Rename {
    /// Whether the dialog is open.
    pub open: RwSignal<bool>,
    /// The title as typed.
    pub draft: RwSignal<String>,
}

impl Rename {
    /// Closed, with nothing typed.
    pub fn new() -> Self {
        Self {
            open: RwSignal::new(false),
            draft: RwSignal::new(String::new()),
        }
    }

    /// Opens the dialog with the map's title as it is now.
    pub fn begin(self, title: &str) {
        self.draft.set(title.to_owned());
        self.open.set(true);
    }
}

impl Default for Rename {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a typed title differs from the one on the map (blank counts as no title).
pub fn changed(current: &str, draft: &str) -> bool {
    current.trim() != draft.trim()
}

/// Writes `title` on the map `id`, over the details as they are read now. Done when the save is.
pub fn write(app: AppState, id: PageId, title: String) -> LocalFuture<Result<(), ApiError>> {
    Box::pin(async move {
        let view = app.call(&GetPage { id }).await?;
        let base = EditableMeta::of(&view.page.meta);
        let mut meta = base.clone();
        title.trim().clone_into(&mut meta.title);
        app.call(&SaveMeta { id, meta, base }).await?;
        Ok(())
    })
}

/// Tells the wiki and the map that the title changed.
fn after_save(app: AppState) {
    changes::bump();
    app.refresh_titles();
}

/// The title on the map as read, if the map is read.
pub fn current(state: MapState) -> Option<String> {
    state.loaded.with_untracked(|loaded| match loaded {
        Loaded::Found(view) => Some(view.title.clone()),
        Loaded::Waiting | Loaded::Missing => None,
    })
}

/// Saves what is typed, and closes the dialog once it is saved.
fn save(app: AppState, state: MapState) {
    let title = state.rename.draft.get_untracked();
    let rename = state.rename;
    spawn_local(async move {
        match write(app, state.id, title).await {
            Ok(()) => {
                rename.open.set(false);
                after_save(app);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The save a typed title needs before a lock or a leave: nothing when it is not changed.
fn pending(app: AppState, state: MapState) -> LocalFuture<()> {
    let rename = state.rename;
    let typed = rename.draft.get_untracked();
    let dirty =
        rename.open.get_untracked() && current(state).is_some_and(|now| changed(&now, &typed));
    if !dirty {
        return Box::pin(async {});
    }
    Box::pin(async move {
        if write(app, state.id, typed).await.is_ok() {
            after_save(app);
        }
    })
}

/// Saves a typed title when the vault locks (the lock waits) or the screen goes.
pub fn guard(state: MapState) {
    let app = use_app();
    let flush: BeforeLock = Rc::new(move || pending(app, state));
    let mine = StoredValue::new_local(Rc::clone(&flush));
    app.before_lock.set_value(Some(flush));
    on_cleanup(move || {
        let ours = app.before_lock.with_value(|now| {
            now.as_ref()
                .is_some_and(|c| Rc::ptr_eq(c, &mine.get_value()))
        });
        if ours {
            app.before_lock.set_value(None);
        }
        spawn_local(pending(app, state));
    });
}

/// The dialog that renames the map.
#[component]
pub fn RenameDialog(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    let app = use_app();
    let rename = state.rename;
    view! {
        <Dialog open=rename.open headline=RENAME_MAP icon="edit">
            <div class="wa-dialog__body">
                <label class="wa-sheet-field wa-sheet-field--wide">
                    <span class="wa-sheet-field__label">{NAME_LABEL}</span>
                    <input class="wa-sheet-field__input" autocomplete="off" prop:value=move || rename.draft.get()
                        on:input=move |event| rename.draft.set(event_target_value(&event))
                        on:keydown=move |event| if event.key() == "Enter" { event.prevent_default(); save(app, state); } />
                </label>
            </div>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| rename.open.set(false)>{CANCEL}</Button>
                <Button on:click=move |_| save(app, state)>{SAVE}</Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn a_title_counts_as_changed_only_when_it_differs_after_trimming() {
        assert!(!changed("Saltwick", "  Saltwick "));
        assert!(changed("", "Harbour"));
        assert!(!changed("", "   "), "blank is no title");
        assert!(changed("Saltwick", ""));
    }
}
