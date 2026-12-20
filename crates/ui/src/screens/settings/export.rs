//! Export: the plain-text backup out and back in (after a warning), and the manuscript.

use leptos::prelude::{AddAnyAttr, IntoView, RwSignal, Set, component, view};
use leptos::task::spawn_local;
use wa_domain::PageId;

use super::backup::{Ask, BackupDialog};
use super::manuscript::{ManuscriptDialog, first_book, start_format};
use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle};
use crate::state::use_app;
use crate::{platform, start};

/// The export section.
#[component]
pub fn Export() -> impl IntoView {
    view! {
        <Section id="export" title="Export">
            {(!platform::is_android()).then(|| view! { <Backup /> })}
            <Compile />
        </Section>
    }
}

/// The plain-text backup: export every page, or import a backup as new pages.
///
/// `?backup=export` or `?backup=import` opens the dialog at start (for screenshots).
#[component]
fn Backup() -> impl IntoView {
    let ask = RwSignal::new(start_ask());
    view! {
        <Row title="Plain-text backup" detail="Every page and snapshot as Markdown files, for Obsidian or any editor. Not encrypted.">
            <Button variant=ButtonStyle::Outlined icon="ios_share" on:click=move |_| ask.set(Some(Ask::Export(None)))>"Export…"</Button>
        </Row>
        <Row title="Import a backup" detail="Adds the pages of a backup folder as new pages; nothing here is changed.">
            <Button variant=ButtonStyle::Outlined icon="folder" on:click=move |_| ask.set(Some(Ask::Import(None)))>"Import…"</Button>
        </Row>
        <BackupDialog ask=ask />
    }
}

/// The dialog the address bar asks for, if any.
fn start_ask() -> Option<Ask> {
    let search = start::search();
    let wanted = start::pairs(&search).find(|(key, _value)| *key == "backup")?;
    match wanted.1 {
        "export" => Some(Ask::Export(None)),
        "import" => Some(Ask::Import(None)),
        _ => None,
    }
}

/// The first book as Markdown or a standard manuscript `.docx`.
///
/// `?manuscript=markdown|docx` opens the dialog at start (for screenshots).
#[component]
fn Compile() -> impl IntoView {
    let app = use_app();
    let root = RwSignal::new(None::<PageId>);
    let start = start_format();
    let pick = move || {
        spawn_local(async move {
            match first_book(app).await {
                Some(book) => root.set(Some(book)),
                None => app.toasts.show("There is no book to export yet."),
            }
        });
    };
    if start.is_some() {
        pick();
    }
    view! {
        <Row title="Export manuscript" detail="Your book as Markdown to read through, or as a standard manuscript .docx for agents and publishers.">
            <Button variant=ButtonStyle::Tonal icon="article" on:click=move |_| pick()>
                "Export…"
            </Button>
        </Row>
        <ManuscriptDialog root=root start=start.unwrap_or_default() />
    }
}
