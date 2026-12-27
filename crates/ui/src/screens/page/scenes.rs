//! Splitting a scene at the cursor and merging it with the next one (ADR 0033).
//!
//! From the page, the binder and the corkboard. What waits to be saved is saved first, or
//! nothing happens; the snackbar takes it back.

use leptos::ev;
use leptos::prelude::{Callback, GetUntracked, GetValue, on_cleanup, window_event_listener};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, Binder, MergeScenes, SceneRefusal, ScenesMerged, SplitScene, TreeNode, UndoScene,
};
use wa_domain::PageId;

use super::changes::{self, Show};
use super::editor::EditorRef;
use super::saver;
use super::session::PageState;
use crate::backend::LocalFuture;
use crate::screens::board::draft;
use crate::state::AppState;
use crate::state::toasts::error_text;

/// Shown when a change could not be saved, so the scenes were left alone.
const UNSAVED: &str = "Nothing was changed: some of your writing could not be saved yet.";
/// Shown when a scene has no scene after it in its chapter.
const LAST: &str = "Nothing follows this page in its chapter, so there is nothing to merge with.";
/// Shown when an undo would drop something newer.
const NOT_UNDONE: &str =
    "Not undone: one of these scenes changed since. The text before is in its snapshots.";

/// Why the scenes were left as they are, and what to do.
pub const fn refused(why: SceneRefusal) -> &'static str {
    match why {
        SceneRefusal::NothingToSplit => {
            "Put the cursor where the new scene should start, with text before and after it."
        },
        SceneRefusal::InsideMarkup => {
            "The cursor is inside a comment or a link. Move it outside, then split."
        },
        SceneRefusal::HasPages => "Only pages with nothing under them can be split or merged.",
        SceneRefusal::NotNext => {
            "The scenes were moved since. Look at their order, then try again."
        },
        SceneRefusal::DifferentKind => "The next page is not of the same kind.",
        SceneRefusal::ConflictCopy => {
            "One of these is a conflict copy. Settle it first, so nothing is there twice."
        },
        SceneRefusal::Changed => "This page changed on another device. Look at it, then try again.",
        SceneRefusal::UndoGone => {
            "Too late to undo. The text before is in the snapshots of the scene."
        },
    }
}

/// Splits the page on screen where its cursor is, and opens the new scene.
pub fn split(app: AppState, state: PageState, editor: EditorRef) {
    let (Some(id), Some(at), Some(base)) =
        (state.id.get_untracked(), editor.cursor(), editor.text())
    else {
        return;
    };
    run(app, vec![id], move || {
        Box::pin(async move {
            let call = SplitScene { id, at, base };
            let made = app.call(&call).await.map_err(|error| error_text(&error))?;
            app.toasts.with_action(
                "The text after the cursor is a new scene now.",
                "Undo",
                Callback::new(move |()| undo(app, made.undo, Some(made.new), id)),
            );
            Ok(Show {
                leave: Some(id),
                to: made.new,
                at: Some(0),
            })
        })
    });
}

/// Merges the page after `id` into it, whichever that is now.
pub fn merge_next(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&Binder).await {
            Ok(tree) => match next_of(&tree, id) {
                Some(next) => merge(app, id, next),
                None => app.toasts.show(LAST),
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Merges page `next` into page `id`.
pub fn merge(app: AppState, id: PageId, next: PageId) {
    run(app, vec![id, next], move || {
        Box::pin(async move {
            let call = MergeScenes { id, next };
            let made = app.call(&call).await.map_err(|error| error_text(&error))?;
            app.toasts.with_action(
                merged(&made),
                "Undo",
                Callback::new(move |()| undo(app, made.undo, None, id)),
            );
            Ok(Show {
                leave: Some(next),
                to: id,
                at: Some(made.at),
            })
        })
    });
}

/// What the snackbar says after a merge.
const fn merged(made: &ScenesMerged) -> &'static str {
    if made.differing {
        "Merged. Where their details differed, the first scene kept its own."
    } else {
        "Merged with the page after it."
    }
}

/// Takes a split or merge back; `gone` is the page that goes with it, `to` the one that stays.
fn undo(app: AppState, undo: u64, gone: Option<PageId>, to: PageId) {
    let pages = gone.into_iter().chain([to]).collect();
    run(app, pages, move || {
        Box::pin(async move {
            let undone = app.call(&UndoScene { undo }).await;
            undone.map_err(|error| {
                if error == ApiError::Scene(SceneRefusal::Changed) {
                    NOT_UNDONE.to_owned()
                } else {
                    error_text(&error)
                }
            })?;
            app.toasts.show("Back as it was");
            Ok(Show {
                leave: gone,
                to,
                at: None,
            })
        })
    });
}

/// Saves what waits, then runs `act` while nothing can be typed; lists and the page on
/// screen follow. Nothing runs while one of `pages` has a change that could not be saved.
fn run(
    app: AppState,
    pages: Vec<PageId>,
    act: impl FnOnce() -> LocalFuture<Result<Show, String>> + 'static,
) {
    if changes::is_busy() {
        return;
    }
    changes::set_busy(true);
    spawn_local(async move {
        if let Some(flush) = app.before_lock.try_get_value().flatten() {
            flush().await;
        }
        draft::flush(app).await;
        if pages.iter().any(|id| saver::unsaved(*id)) || draft::waiting() {
            app.toasts.show(UNSAVED);
        } else {
            match act().await {
                Ok(show) => {
                    changes::bump();
                    changes::bump_snapshots();
                    app.refresh_titles();
                    app.refresh_sync();
                    changes::ask_show(show);
                },
                Err(why) => app.toasts.show(why),
            }
        }
        changes::set_busy(false);
    });
}

/// The page right after `id` under the same parent, if it has one.
pub fn next_of(tree: &[TreeNode], id: PageId) -> Option<PageId> {
    match tree.iter().position(|node| node.page.id == id) {
        Some(at) => tree.get(at + 1).map(|node| node.page.id),
        None => tree.iter().find_map(|node| next_of(&node.children, id)),
    }
}

/// Whether a key press is the split shortcut: Enter with exactly Ctrl+Shift, or Cmd+Shift.
pub const fn is_split_key(key: &str, command_shift: bool) -> bool {
    command_shift && key.eq_ignore_ascii_case("enter")
}

/// Ctrl+Shift+Enter (Cmd+Shift+Enter on a Mac) splits the page on screen.
pub fn shortcut(app: AppState, state: PageState, editor: EditorRef) {
    let keys = window_event_listener(ev::keydown, move |event| {
        let held = (event.ctrl_key() || event.meta_key()) && event.shift_key() && !event.alt_key();
        if is_split_key(&event.key(), held) && !event.default_prevented() && !event.repeat() {
            event.prevent_default();
            split(app, state, editor);
        }
    });
    on_cleanup(move || keys.remove());
}
