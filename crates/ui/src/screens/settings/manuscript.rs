//! The manuscript export dialog: a book, part or chapter as Markdown to read through or
//! copy, or as a standard manuscript `.docx` for agents and publishers (desktop).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny,
    IntoView, PropAttribute, RwSignal, Set, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Binder, CompileManuscript};
use wa_domain::PageId;

use super::manuscript_docx::DocxForm;
use crate::backend::LocalFuture;
use crate::components::{Button, ButtonStyle, Dialog, Segmented};
use crate::state::{AppState, use_app};
use crate::{platform, start};

/// How the manuscript leaves the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// One Markdown document, shown with Copy.
    #[default]
    Markdown,
    /// A standard manuscript `.docx` file, saved where the writer picks (desktop).
    Docx,
}

/// The export dialog, open while `root` holds a page.
#[component]
pub fn ManuscriptDialog(
    /// The book, part or chapter; set back to `None` when the dialog closes.
    root: RwSignal<Option<PageId>>,
    /// The format shown first.
    #[prop(optional)]
    start: Format,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let format = RwSignal::new(start);
    let text = RwSignal::new(String::new());
    Effect::new(move |_| {
        let wanted = root.with(Option::is_some);
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && root.with_untracked(Option::is_some) {
            root.set(None);
        }
    });
    Effect::new(move |_| {
        if let (Some(id), Format::Markdown) = (root.get(), format.get()) {
            compile(app, id, text);
        }
    });
    let choices = vec![
        (Format::Markdown, "Markdown"),
        (Format::Docx, "DOCX (standard manuscript)"),
    ];
    view! {
        <Dialog open=open headline="Export manuscript" icon="article">
            {(!platform::is_android()).then(|| view! {
                <div class="wa-manuscript__format">
                    <Segmented label="Format" options=choices selected=format on_select=move |chosen| format.set(chosen) />
                </div>
            })}
            {move || match format.get() {
                Format::Markdown => view! { <MarkdownPane text=text open=open /> }.into_any(),
                Format::Docx => view! { <DocxForm root=root open=open /> }.into_any(),
            }}
        </Dialog>
    }
}

/// The compiled text with Copy and Close.
#[component]
fn MarkdownPane(text: RwSignal<String>, open: RwSignal<bool>) -> impl IntoView {
    let app = use_app();
    view! {
        <p class="wa-dialog__body">"One Markdown document, to read through or paste elsewhere."</p>
        <textarea class="wa-compiled" readonly rows="12" aria-label="Manuscript" prop:value=move || text.get()></textarea>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| platform::clipboard::copy_told(app, &text.get_untracked())>
                "Copy"
            </Button>
            <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Close"</Button>
        </div>
    }
}

/// Compiles `root` into `text`.
fn compile(app: AppState, root: PageId, text: RwSignal<String>) {
    spawn_local(async move {
        match app.call(&CompileManuscript { root }).await {
            Ok(manuscript) => text.set(manuscript),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The first book of the binder; `None` when there is none.
pub fn first_book(app: AppState) -> LocalFuture<Option<PageId>> {
    Box::pin(async move {
        let tree = app.call(&Binder).await.ok()?;
        Some(tree.first()?.page.id)
    })
}

/// The format the address bar asks to open the dialog at (`?manuscript=markdown|docx`).
pub fn start_format() -> Option<Format> {
    let search = start::search();
    let wanted = start::pairs(&search).find(|(key, _value)| *key == "manuscript")?;
    match wanted.1 {
        "docx" => Some(Format::Docx),
        _ => Some(Format::Markdown),
    }
}
