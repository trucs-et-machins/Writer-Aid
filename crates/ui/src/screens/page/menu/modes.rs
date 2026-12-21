//! The page menu's switches: focus mode, typewriter scrolling, edit lens, reading marks and
//! Markdown symbols.

use leptos::prelude::{AddAnyAttr, Get, IntoView, Set, With, component, view};
use wa_api::{MarksInEditor, Markup};

use super::super::hat;
use crate::components::MenuItem;
use crate::layout::use_shell;
use crate::state::use_app;

/// Focus mode (only the text, dimmed around the current paragraph), typewriter scrolling,
/// the edit lens (Ctrl+Shift+E), the reading marks on the text and the Markdown symbols.
#[component]
pub fn ModeItems() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let focus = move || {
        let on = shell.focus.get();
        view! {
            <MenuItem
                icon=if on { "visibility" } else { "visibility_off" }
                label=if on { "Leave focus mode" } else { "Focus mode" }
                on:click=move |_| shell.focus.set(!on)
            />
        }
    };
    let typewriter = move || {
        let on = app.settings.with(|settings| settings.editor.typewriter);
        view! {
            <MenuItem
                icon=if on { "check" } else { "text_fields" }
                label="Typewriter scrolling"
                on:click=move |_| app.edit_settings(|settings| settings.editor.typewriter = !on)
            />
        }
    };
    let lens = move || {
        let on = shell.lens.get();
        view! {
            <MenuItem
                icon=if on { "check" } else { "segment" }
                label="Edit lens"
                on:click=move |_| {
                    shell.lens.set(!on);
                    if !on {
                        hat::edit(shell);
                    }
                }
            />
        }
    };
    view! { {focus} {typewriter} {lens} <MarksItem /> <SymbolsItem /> }
}

/// "Reading marks": shows or hides them on the text; showing them puts on the Edit hat.
#[component]
fn MarksItem() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    move || {
        let on = app
            .settings
            .with(|s| s.editor.marks == MarksInEditor::Shown);
        let next = if on {
            MarksInEditor::Hidden
        } else {
            MarksInEditor::Shown
        };
        view! {
            <MenuItem
                icon=if on { "check" } else { "bookmark" }
                label="Reading marks"
                on:click=move |_| {
                    app.edit_settings(|settings| settings.editor.marks = next);
                    if !on {
                        hat::edit(shell);
                    }
                }
            />
        }
    }
}

/// "Show Markdown symbols": switches between symbols hidden (but on the line being edited)
/// and shown everywhere. Ticked whenever symbols show, Plain included; both hats keep it.
#[component]
fn SymbolsItem() -> impl IntoView {
    let app = use_app();
    move || {
        let shown = app.settings.with(|s| s.editor.markup != Markup::Hidden);
        let next = if shown {
            Markup::Hidden
        } else {
            Markup::Everywhere
        };
        view! {
            <MenuItem
                icon=if shown { "check" } else { "title" }
                label="Show Markdown symbols"
                on:click=move |_| app.edit_settings(|settings| settings.editor.markup = next)
            />
        }
    }
}
