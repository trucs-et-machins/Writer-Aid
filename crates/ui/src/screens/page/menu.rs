//! The page's overflow menu.
//!
//! Read, interview (sheets), graph of links, find and replace, snapshot now, split, merge, freeze the draft, cuts, writing sprint,
//! focus mode, typewriter scrolling, edit lens, reading marks, Markdown symbols, plain-text
//! export, stop for
//! today, trash.

pub mod freeze;
pub mod modes;
pub mod stop;

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, Get, GetUntracked, IntoView, LocalStorage, Memo,
    RwSignal, Set, Show, StoredValue, With, WithUntracked, WithValue, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{RestorePage, TrashPage};
use wa_domain::{Behavior, PageId};

use self::freeze::FreezeDialog;
use self::modes::ModeItems;
use self::stop::StopDialog;
use super::details::snapshots;
use super::editor::EditorRef;
use super::session::PageState;
use super::sprint::SprintDialog;
use super::text::behavior;
use super::{changes, saver, scenes};
use crate::components::{Menu, MenuItem};
use crate::platform;
use crate::screens::interview::flow::can_interview;
use crate::screens::replace;
use crate::screens::settings::backup::{Ask, BackupDialog};
use crate::state::{AppState, use_app, use_sprint};

/// Goes to an address; kept in the component so menu items stay `Copy`.
type Leave = StoredValue<Box<dyn Fn(&str)>, LocalStorage>;

/// The menu and the dialogs it opens.
#[component]
pub fn PageMenu(
    /// The page on screen.
    state: PageState,
    /// Its editor.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let sprint = use_sprint();
    let freezing = RwSignal::new(false);
    let stopping = RwSignal::new(false);
    let backup = RwSignal::new(None::<Ask>);
    let navigate = use_navigate();
    let leave: Leave = StoredValue::new_local(Box::new(move |path: &str| {
        navigate(path, NavigateOptions::default());
    }));
    let manuscript = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .is_some_and(|v| behavior(v) == Behavior::Manuscript)
        })
    });
    let sheet = has_sheet(state);
    view! {
        <Menu label="More">
            <MenuItem icon="visibility" label="Read" on:click=move |_| read(app, state, editor, leave) />
            <Show when=move || sheet.get()>
                <MenuItem icon="person" label="Interview…" on:click=move |_| interview(app, state, editor, leave) />
            </Show>
            <MenuItem icon="link" label="Graph of links" on:click=move |_| graph(app, state, editor, leave) />
            <MenuItem icon="edit" label="Find and replace…" on:click=move |_| find(app, state, editor, leave) />
            <MenuItem icon="history" label="Snapshot now" on:click=move |_| snapshots::take(app, state, editor) />
            <Show when=move || manuscript.get()>
                <MenuItem icon="horizontal_rule" label="Split at the cursor" on:click=move |_| scenes::split(app, state, editor) />
                <MenuItem icon="add_link" label="Merge with the next" on:click=move |_| merge(app, state) />
                <MenuItem icon="bookmark" label="Freeze draft…" on:click=move |_| freezing.set(true) />
            </Show>
            <MenuItem icon="restore_from_trash" label="Cuts from this page" on:click=move |_| cuts_of(app, state, editor, leave) />
            <MenuItem icon="edit_note" label="Writing sprint…" on:click=move |_| sprint.dialog().set(true) />
            <ModeItems />
            <hr class="wa-menu__divider" />
            <Show when=|| !platform::is_android()>
                <MenuItem icon="ios_share" label="Export as plain text…" on:click=move |_| export(app, state, editor, backup) />
            </Show>
            <MenuItem icon="dark_mode" label="Stop for today…" on:click=move |_| stopping.set(true) />
            <MenuItem
                icon="delete"
                label="Move to trash"
                danger=true
                on:click=move |_| trash(app, state, editor, leave, manuscript.get_untracked())
            />
        </Menu>
        <FreezeDialog open=freezing state=state editor=editor />
        <StopDialog open=stopping state=state editor=editor />
        <SprintDialog />
        <BackupDialog ask=backup />
    }
}

/// Saves, then asks where to export this page and what lies under it, as the binder does.
fn export(app: AppState, state: PageState, editor: EditorRef, backup: RwSignal<Option<Ask>>) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    backup.set(Some(Ask::Export(Some(id))));
}

/// Saves, then opens the reading view at this page (and what lies under it).
fn read(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        leave.try_with_value(|go| go(&format!("/read?from={id}")));
    });
}

/// Merges the page after this one into it.
fn merge(app: AppState, state: PageState) {
    if let Some(id) = state.id.get_untracked() {
        scenes::merge_next(app, id);
    }
}

/// Whether the page has a sheet to interview (tracked).
fn has_sheet(state: PageState) -> Memo<bool> {
    Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .and_then(|view| view.template.as_ref())
                .is_some_and(can_interview)
        })
    })
}

/// Saves, then asks the sheet's questions one by one.
fn interview(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    leave.try_with_value(|go| go(&format!("/page/{id}/interview")));
}

/// Saves, then opens the graph centred on this page.
fn graph(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        leave.try_with_value(|go| go(&crate::screens::graph::href(id)));
    });
}

/// Saves, then opens the replace screen: in this part of the manuscript, or for the name of a
/// page of the wiki.
fn find(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    let manuscript = state.view.with_untracked(|view| {
        view.as_ref()
            .is_some_and(|view| behavior(view) == Behavior::Manuscript)
    });
    let href = if manuscript {
        replace::href_in(id)
    } else {
        state
            .meta
            .with_untracked(|meta| replace::href_for(&meta.title))
    };
    state.flush(app, editor);
    leave.try_with_value(|go| go(&href));
}

/// Saves, then lists what was cut from this page.
fn cuts_of(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        leave.try_with_value(|go| go(&crate::screens::cuts::list_href(Some(id))));
    });
}

/// Saves, moves the page to the trash (with Undo), and goes back to its list.
fn trash(app: AppState, state: PageState, editor: EditorRef, leave: Leave, manuscript: bool) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    let list = if manuscript { "/binder" } else { "/wiki" };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        match app.call(&TrashPage { id }).await {
            Ok(()) => {
                changes::bump();
                app.refresh_titles();
                let undo = Callback::new(move |()| restore(app, id));
                app.toasts.with_action("Moved to trash", "Undo", undo);
                leave.try_with_value(|go| go(list));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Takes a page back out of the trash (the snackbar's Undo).
fn restore(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&RestorePage { id }).await {
            Ok(()) => {
                changes::bump();
                app.refresh_titles();
                app.toasts.show("Back where it was");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
