//! One page (`/page/:id`): top bar, the sheet of story-bible kinds, the editor, the details
//! (inspector on expanded windows, a bottom sheet elsewhere) and the thumb bar on phones.
//!
//! The demo build also opens `/page/demo:<key>` (see `wa_workspace::demo_page_id`),
//! `?at=<byte offset>` puts the cursor there and `?details` opens the details sheet. The page
//! screen keeps [`crate::state::AppState::current_page`] in step, which points the list pane
//! at the binder or the wiki.

pub mod bar;
pub mod changes;
pub mod details;
pub mod editor;
pub mod events;
pub mod hat;
pub mod highlights;
pub mod lastopen;
pub mod menu;
pub mod mount;
pub mod saver;
pub mod scenes;
pub mod session;
pub mod sheet;
pub mod sprint;
pub mod text;
pub mod thumbs;

use std::rc::Rc;

use leptos::ev;
use leptos::html;
use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, NodeRef,
    NodeRefAttribute, OnAttribute, PropAttribute, RwSignal, Set, Show, With, WithUntracked,
    component, on_cleanup, view, window_event_listener,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate, use_params_map};
use wa_domain::PageId;

use self::bar::PageBar;
use self::details::{Details, InspectorPane};
use self::editor::EditorRef;
use self::events::Go;
use self::menu::PageMenu;
use self::session::PageState;
use self::sheet::Sheet;
use self::thumbs::ThumbBar;
use crate::components::{BottomSheet, EmptyState};
use crate::layout::{Shell, use_inspector, use_shell};
use crate::screens::cuts::bar::PutBackBar;
use crate::state::{AppState, WindowClass, use_app};

/// The page screen.
#[component]
pub fn PageScreen() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let state = PageState::new();
    let node = NodeRef::<html::Div>::new();
    let scroller = NodeRef::<html::Div>::new();
    let navigate = use_navigate();
    let go: Go = Rc::new(move |path: &str| navigate(path, NavigateOptions::default()));
    let editor = mount::wire(app, shell, state, node, go);
    let info = RwSignal::new(asks_details(&crate::start::search()));
    let typing = RwSignal::new(false);
    follow_address(app, state, editor);
    sheet_follows(state, info);
    modes(app, shell);
    inspector(app, state, editor, scroller);
    view! {
        <PageBar state=state editor=editor info=info>
            <PageMenu state=state editor=editor />
        </PageBar>
        <PutBackBar state=state editor=editor />
        <div class="wa-pane__body wa-page" node_ref=scroller>
            <Show when=move || state.missing.get()>
                <EmptyState
                    icon="search"
                    title="This page is not here"
                    body="It may have been deleted, or the link is out of date."
                >
                    <a class="wa-btn wa-btn--tonal" href="/binder">"Open the binder"</a><a class="wa-btn wa-btn--text" href="/trash">"Look in the trash"</a>
                </EmptyState>
            </Show>
            <Sheet state=state />
            <div
                class="wa-page__editor"
                class:wa-page__editor--gone=move || state.missing.get()
                prop:inert=changes::busy
                node_ref=node
                on:focusin=move |_| typing.set(true)
                on:focusout=move |_| typing.set(false)
            ></div>
        </div>
        <Show when=move || typing.get() && (app.window.get() == WindowClass::Compact || app.keyboard.get())>
            <ThumbBar editor=editor />
        </Show>
        <Show when=move || app.window.get() != WindowClass::Expanded>
            <BottomSheet open=info title="Details">
                <Show when=move || info.get()>
                    <Details state=state editor=editor />
                </Show>
            </BottomSheet>
        </Show>
    }
}

/// Shows the details in the inspector of expanded windows, and scrolls a newly opened page
/// to its top.
fn inspector(app: AppState, state: PageState, editor: EditorRef, scroller: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if state.id.get().is_some()
            && let Some(body) = scroller.get_untracked()
        {
            body.set_scroll_top(0);
        }
    });
    use_inspector(move || {
        let wide = app.window.get() == WindowClass::Expanded;
        if wide && state.id.with(Option::is_some) {
            view! { <InspectorPane state=state editor=editor /> }.into_any()
        } else {
            ().into_any()
        }
    });
}

/// Opens the page the address names, keeps the app's current page in step, and moves the
/// cursor when only `?at=` changes.
fn follow_address(app: AppState, state: PageState, editor: EditorRef) {
    let params = use_params_map();
    let location = use_location();
    Effect::new(move |_| {
        let id = params
            .with(|params| params.get("id"))
            .as_deref()
            .and_then(page_id);
        app.current_page.set(id);
        match id {
            Some(id) => state.open(app, editor, id, cursor_at(&location.search.get_untracked())),
            None => state.missing.set(true),
        }
    });
    let at = Memo::new(move |_| cursor_at(&location.search.get()));
    Effect::new(move |before: Option<Option<String>>| {
        let id = params.with_untracked(|params| params.get("id"));
        if let (Some(offset), Some(true)) = (at.get(), before.map(|before| before == id)) {
            editor.cursor_to(offset);
            editor.focus();
        }
        id
    });
}

/// Closes the details sheet when another page opens (a name under "True then", say), unless
/// the new address asks for it. The first page keeps what its address asked.
fn sheet_follows(state: PageState, info: RwSignal<bool>) {
    let location = use_location();
    let shown = RwSignal::new(None::<PageId>);
    Effect::new(move |_| {
        let Some(id) = state.id.get() else {
            return;
        };
        let asks = asks_details(&location.search.get_untracked());
        let before = shown.get_untracked();
        shown.set(Some(id));
        if let Some(open) = sheet_after_move(before, id, asks) {
            info.set(open);
        }
    });
}

/// What the details sheet becomes when the page on screen is `id`: `Some(asks)` when another
/// page than `previous` opens, where the address's own wish decides; `None` keeps it as it is.
pub fn sheet_after_move(previous: Option<PageId>, id: PageId, asks: bool) -> Option<bool> {
    previous.filter(|before| *before != id).map(|_| asks)
}

/// The keys of focus mode, the edit lens and the hats.
fn modes(app: AppState, shell: Shell) {
    focus_mode(shell);
    edit_lens(shell);
    hat::shortcut(app, shell);
}

/// Escape leaves focus mode; leaving the page ends it.
fn focus_mode(shell: Shell) {
    let keys = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" && shell.focus.get_untracked() {
            shell.focus.set(false);
        }
    });
    on_cleanup(move || {
        keys.remove();
        shell.focus.set(false);
    });
}

/// Ctrl+Shift+E (Cmd+Shift+E on a Mac) turns the edit lens on or off; the demo's `?lens`
/// starts with it on.
fn edit_lens(shell: Shell) {
    if cfg!(feature = "demo")
        && crate::start::pairs(&crate::start::search()).any(|(k, _)| k == "lens")
    {
        shell.lens.set(true);
    }
    let keys = window_event_listener(ev::keydown, move |event| {
        let held = (event.ctrl_key() || event.meta_key()) && event.shift_key() && !event.alt_key();
        if is_lens_key(&event.key(), held) && !event.default_prevented() {
            event.prevent_default();
            let on = !shell.lens.get_untracked();
            shell.lens.set(on);
            if on {
                hat::edit(shell);
            }
        }
    });
    on_cleanup(move || keys.remove());
}

/// Whether a key press is the edit lens shortcut: E with exactly Ctrl+Shift (`command_shift`),
/// or Cmd+Shift on a Mac.
pub const fn is_lens_key(key: &str, command_shift: bool) -> bool {
    command_shift && key.eq_ignore_ascii_case("e")
}

/// The page an address names: an id, or in the demo `demo:<key>`.
pub fn page_id(raw: &str) -> Option<PageId> {
    #[cfg(feature = "demo")]
    if let Some(key) = raw.strip_prefix("demo:") {
        return Some(wa_workspace::demo_page_id(key));
    }
    raw.parse().ok()
}

/// Whether a query string asks for the details sheet (`?details`), as a link or a shot can.
pub fn asks_details(search: &str) -> bool {
    crate::start::pairs(search).any(|(key, _value)| key == "details")
}

/// The `?at=` byte offset of a query string, if any (digits only; the rest is ignored).
pub fn cursor_at(search: &str) -> Option<u32> {
    let (_key, value) = crate::start::pairs(search).find(|(key, _value)| *key == "at")?;
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

#[cfg(test)]
mod tests;
