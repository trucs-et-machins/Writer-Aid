//! The editor's life on the page screen: mounted once its node is in the page, kept in step
//! with the settings and the link titles, flushed when the app hides or locks, destroyed
//! with the screen.

use std::rc::Rc;

use leptos::html;
use leptos::prelude::{
    Effect, Get, GetUntracked, LocalStorage, Memo, NodeRef, RwSignal, Set, SetValue, StoredValue,
    UpdateValue, With, document, on_cleanup,
};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::editor::{self, EditorConfig, EditorRef};
use super::events::{self, Go, Page};
use super::session::PageState;
use super::{changes, hat, highlights, lastopen, saver, scenes};
use crate::backend::LocalFuture;
use crate::layout::Shell;
use crate::screens::cuts::putback;
use crate::state::{AppState, Dictionary, use_dictionary};

/// Shown when what was typed went into a new page, because this one was deleted elsewhere.
const RESCUED: &str =
    "This page was deleted on another device. Your writing is safe in a new page, tagged conflict.";

/// Mounts the editor into `node`, wires it to the page, and tears it down on unmount.
pub fn wire(
    app: AppState,
    shell: Shell,
    state: PageState,
    node: NodeRef<html::Div>,
    go: Go,
) -> EditorRef {
    let editor = EditorRef::new();
    let ready = RwSignal::new(false);
    let dictionary = use_dictionary();
    dictionary.refresh(app);
    let (moving, scenes_go) = (Rc::clone(&go), Rc::clone(&go));
    let page = Page {
        app,
        state,
        dictionary,
        editor,
    };
    node.on_load(move |el| {
        let config = settings(app, shell, dictionary);
        if mount_into(&el, &config, &page, go) {
            ready.set(true);
        }
    });
    Effect::new(move |_| {
        let config = settings(app, shell, dictionary);
        if ready.get() {
            editor.configure(&config);
        }
    });
    Effect::new(move |_| {
        let json = app.titles.with(|titles| serde_json::to_string(titles).ok());
        if let (true, Some(json)) = (ready.get(), json) {
            editor.titles(&json);
        }
    });
    follow_saves(app, state, moving);
    highlights::follow(app, state, editor, ready);
    putback::follow(app, state, editor, ready);
    follow_status(app, state);
    follow_scenes(app, state, editor, scenes_go);
    follow_changes(app, state, editor, dictionary);
    guard(app, state, editor);
    editor
}

/// Looks the page up again after each sync round, and when something else changed its text.
fn follow_changes(app: AppState, state: PageState, editor: EditorRef, dictionary: Dictionary) {
    let synced = Memo::new(move |_| app.sync.with(|sync| sync.as_ref()?.last_success));
    Effect::new(move |before: Option<_>| {
        let now = synced.get();
        if before.is_some_and(|before| before != now) {
            state.refresh(app, editor);
            dictionary.refresh(app);
        }
        now
    });
    Effect::new(move |before: Option<u64>| {
        let now = changes::track_refresh();
        if before.is_some_and(|before| before != now) {
            state.refresh(app, editor);
        }
        now
    });
}

/// Mounts the editor in `el` and shows the page in it; false when the editor bundle is missing.
fn mount_into(el: &HtmlElement, config: &EditorConfig, page: &Page, go: Go) -> bool {
    let on = *page;
    let Some(mounted) = editor::mount(el, config, move |event| {
        events::handle(&on, &go, event);
    }) else {
        return false;
    };
    page.editor.attach(mounted);
    page.state.reveal(page.editor);
    if let Some(source) = demo_tip() {
        page.editor.show_tip(&source);
    }
    true
}

/// The demo's `?tip=spell|mark|lens|link`: opens that card, for screenshots.
fn demo_tip() -> Option<String> {
    if !cfg!(feature = "demo") {
        return None;
    }
    let search = crate::start::search();
    crate::start::pairs(&search)
        .find(|(key, _)| *key == "tip")
        .map(|(_, source)| source.to_owned())
}

/// Sets the status of the page on screen when another screen asks for it.
fn follow_status(app: AppState, state: PageState) {
    Effect::new(move |_| {
        if let Some((id, status)) = changes::take_status()
            && state.id.get_untracked() == Some(id)
        {
            state.edit(app, false, |meta| meta.status = Some(status));
        }
    });
}

/// Shows the word count of each save of the page on screen, and follows a save that went
/// into a new page because this one was deleted elsewhere.
fn follow_saves(app: AppState, state: PageState, go: Go) {
    Effect::new(move |_| {
        if let Some((id, saved)) = saver::last()
            && state.id.get_untracked() == Some(id)
        {
            state.words.set(saved.words);
            if let Some(to) = saved.moved_to {
                app.toasts.show(RESCUED);
                go(&format!("/page/{to}"));
            }
        }
    });
}

/// Follows splits, merges and their undo; one asked before this screen was there is dropped.
fn follow_scenes(app: AppState, state: PageState, editor: EditorRef, go: Go) {
    scenes::shortcut(app, state, editor);
    Effect::new(move |before: Option<()>| {
        let (Some(show), Some(())) = (changes::take_show(), before) else {
            return;
        };
        let shown = state.id.get_untracked();
        if show.leave.is_some() && shown == show.leave {
            let at = show.at.map_or_else(String::new, |at| format!("?at={at}"));
            go(&format!("/page/{}{at}", show.to));
        } else if show.at.is_some() && shown == Some(show.to) {
            state.open(app, editor, show.to, show.at);
        } else {
            state.refresh(app, editor);
        }
    });
}

/// The editor settings for the current preferences, theme, focus mode, lens and hat (tracked).
fn settings(app: AppState, shell: Shell, dictionary: Dictionary) -> EditorConfig {
    let dark = app.dark();
    let focus = shell.focus.get();
    let lens = shell.lens.get();
    let words = dictionary.words();
    let hat = hat::wearing(app, shell);
    app.settings.with(|settings| {
        EditorConfig::new(&settings.editor, dark)
            .focused(focus)
            .lensed(lens)
            .spelled(words)
            .hatted(hat)
    })
}

/// Saves before locking and when the app hides; cleans up when the screen goes.
fn guard(app: AppState, state: PageState, editor: EditorRef) {
    let flush: Rc<dyn Fn() -> LocalFuture<()>> = Rc::new(move || {
        state.flush(app, editor);
        lastopen::flush(app);
        saver::settled()
    });
    app.before_lock.set_value(Some(flush));
    let hidden = Closure::<dyn FnMut()>::new(move || {
        if document().hidden() {
            state.flush(app, editor);
            lastopen::flush(app);
        }
    });
    let added: Result<(), JsValue> = document()
        .add_event_listener_with_callback("visibilitychange", hidden.as_ref().unchecked_ref());
    let listener: StoredValue<_, LocalStorage> =
        StoredValue::new_local(added.ok().map(|()| hidden));
    on_cleanup(move || {
        state.flush(app, editor);
        lastopen::flush(app);
        editor.destroy();
        saver::close();
        app.before_lock.set_value(None);
        app.current_page.set(None);
        if let Some(callback) = listener.try_update_value(Option::take).flatten() {
            let _removed: Result<(), JsValue> = document().remove_event_listener_with_callback(
                "visibilitychange",
                callback.as_ref().unchecked_ref(),
            );
        }
    });
}
