//! The parts of the reading screen that show writing: the text, the notes, the pages below.

use leptos::either::Either;
use leptos::prelude::{ClassAttribute, CollectView, ElementChild, IntoView, view};
use wa_api::{TrashText, TrashedBelow};

use super::HREF;
use crate::components::ListItem;
use crate::screens::page::text::{shown_title, words};
use crate::screens::search::kit::kind_icon;

/// Everything written: title, sheet and text.
pub fn written(text: TrashText) -> impl IntoView {
    let line = |label: &'static str, value: String| {
        (!value.trim().is_empty()).then(|| (label.to_owned(), value))
    };
    let known = [
        line("Synopsis", text.synopsis),
        line("Also called", text.aliases.join(", ")),
        line("Tags", text.tags.join(", ")),
    ];
    let rows: Vec<(String, String)> = known.into_iter().flatten().chain(text.fields).collect();
    let sheet = (!rows.is_empty()).then(|| {
        let rows = rows
            .into_iter()
            .map(|(label, value)| view! { <div><dt>{label}</dt><dd>{value}</dd></div> });
        view! { <dl class="wa-trash__sheet">{rows.collect_view()}</dl> }
    });
    let body = if text.body.trim().is_empty() {
        Either::Left(view! { <p class="wa-trash__place">"No text on this page."</p> })
    } else {
        Either::Right(view! { <div class="wa-trash__body">{text.body}</div> })
    };
    view! {
        <article class="wa-trash__paper">
            <h2 class="wa-trash__heading">{shown_title(&text.title)}</h2>
            {sheet}
            {body}
        </article>
    }
}

/// The notes on its marks, relationships and pins.
pub fn noted(notes: Vec<(String, String)>) -> Option<impl IntoView> {
    (!notes.is_empty()).then(|| {
        let rows = notes
            .into_iter()
            .map(|(about, note)| view! { <div><dt>{about}</dt><dd>{note}</dd></div> });
        view! {
            <section class="wa-trash__paper">
                <h2 class="wa-trash__heading">"Notes and connections"</h2>
                <dl class="wa-trash__sheet">{rows.collect_view()}</dl>
            </section>
        }
    })
}

/// The trashed pages below, each to read or restore on its own.
pub fn under(below: Vec<TrashedBelow>) -> Option<impl IntoView> {
    (!below.is_empty()).then(|| {
        let rows = below.into_iter().map(|page| {
            let line = if page.together {
                words(page.words)
            } else {
                format!("{} · trashed at another time", words(page.words))
            };
            view! {
                <ListItem
                    headline=shown_title(&page.title)
                    supporting=line
                    icon=kind_icon(page.kind.as_str())
                    href=format!("{HREF}/{}", page.id)
                />
            }
        });
        view! {
            <h2 class="wa-trash__heading">"Below it, also in the trash"</h2>
            <div class="wa-list wa-list--inset">{rows.collect_view()}</div>
        }
    })
}
