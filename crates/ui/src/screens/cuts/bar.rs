//! The bar on a page whose text changed around a cut: put it at the end, copy it, or leave it.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, Set, component, view,
};

use super::putback;
use crate::components::{Button, ButtonStyle, IconButton};
use crate::platform::clipboard;
use crate::screens::page::editor::EditorRef;
use crate::screens::page::session::PageState;
use crate::state::use_app;

/// Shown while the place of a cut is in doubt. Nothing was inserted; the cut is in the jar.
#[component]
pub fn PutBackBar(
    /// The page on screen.
    state: PageState,
    /// Its editor.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let at_end = move |_| {
        if let Some(back) = state.doubt.get_untracked() {
            putback::insert(app, state, editor, back, true);
        }
    };
    let copy = move |_| {
        if let Some(back) = state.doubt.get_untracked() {
            clipboard::copy_told(app, &back.text);
        }
    };
    let bar = move || {
        state.doubt.get().map(|_back| {
            view! {
                <div class="wa-cuts__bar">
                    <p class="wa-cuts__bar-text">"This part has changed. The cut is still in the jar."</p>
                    <div class="wa-cuts__bar-actions">
                        <Button variant=ButtonStyle::Tonal on:click=at_end>"Put at the end"</Button>
                        <Button variant=ButtonStyle::Text on:click=copy>"Copy"</Button>
                        <IconButton icon="close" label="Leave it in the jar" on:click=move |_| state.doubt.set(None) />
                    </div>
                </div>
            }
        })
    };
    view! { <div role="status" aria-live="polite">{bar}</div> }
}
