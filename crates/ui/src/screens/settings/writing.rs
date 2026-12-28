//! Writing: the starting hat, focus mode, typewriter, Markdown symbols, French typography, long cuts, edit lens language.

use leptos::prelude::{IntoView, Signal, With, component, view};
use wa_api::{Hat, LensLanguage, Markup, Typography};

use super::cuts::CutsRow;
use super::row::{Row, Section, SwitchRow};
use crate::components::Segmented;
use crate::state::use_app;

/// The starting hat, focus mode, typewriter scrolling, Markdown symbols, French typography, long cuts and the edit lens
/// language.
#[component]
pub fn Writing() -> impl IntoView {
    let app = use_app();
    view! {
        <Section id="writing" title="Writing">
            <StartRow />
            <SwitchRow
                title="Focus mode"
                detail="Dim every paragraph except the one you are writing."
                checked=Signal::derive(move || app.settings.with(|s| s.editor.focus_mode))
                on_toggle=move |on| app.edit_settings(|s| s.editor.focus_mode = on)
            />
            <SwitchRow
                title="Typewriter scrolling"
                detail="Keep the line you are writing in the middle of the screen."
                checked=Signal::derive(move || app.settings.with(|s| s.editor.typewriter))
                on_toggle=move |on| app.edit_settings(|s| s.editor.typewriter = on)
            />
            <MarkdownRow />
            <SwitchRow
                title="French typography"
                detail="As you type: «\u{202f}guillemets\u{202f}» and no-break spaces before ;\u{a0}:\u{a0}!\u{a0}?"
                checked=Signal::derive(move || {
                    app.settings.with(|s| s.editor.typography == Typography::French)
                })
                on_toggle=move |on| {
                    app.edit_settings(|s| {
                        s.editor.typography = if on { Typography::French } else { Typography::English };
                    });
                }
            />
            <CutsRow />
            <Row title="Edit lens language" detail="Word lists for repeated and filter words." stack=true>
                <Segmented
                    label="Edit lens language"
                    options=vec![
                        (LensLanguage::Auto, "Auto"),
                        (LensLanguage::English, "English"),
                        (LensLanguage::French, "French"),
                    ]
                    selected=Signal::derive(move || app.settings.with(|s| s.editor.lens_language))
                    on_select=move |chosen| app.edit_settings(|s| s.editor.lens_language = chosen)
                />
            </Row>
        </Section>
    }
}

/// How Markdown symbols show: hidden but on the line being edited (the default), shown
/// dimmed on every line, or plain text without styling.
#[component]
fn MarkdownRow() -> impl IntoView {
    let app = use_app();
    view! {
        <Row
            title="Markdown symbols"
            detail="The * _ # > and link brackets. Hidden shows them only on the line you are editing; the page menu switches too."
            stack=true
        >
            <Segmented
                label="Markdown symbols"
                options=vec![
                    (Markup::Hidden, "Hidden"),
                    (Markup::Everywhere, "Shown everywhere"),
                    (Markup::Plain, "Plain"),
                ]
                selected=Signal::derive(move || app.settings.with(|s| s.editor.markup))
                on_select=move |chosen| app.edit_settings(|s| s.editor.markup = chosen)
            />
        </Row>
    }
}

/// The hat each session starts in (Edit by default).
#[component]
fn StartRow() -> impl IntoView {
    let app = use_app();
    view! {
        <Row
            title="Start in"
            detail="Draft hides the edit lens, spelling, reading marks and cards. Switch on any page, or with Ctrl+Shift+H."
            stack=true
        >
            <Segmented
                label="Start in"
                options=vec![(Hat::Draft, "Draft"), (Hat::Edit, "Edit")]
                selected=Signal::derive(move || app.settings.with(|s| s.editor.hat))
                on_select=move |chosen| app.edit_settings(|s| s.editor.hat = chosen)
            />
        </Row>
    }
}
