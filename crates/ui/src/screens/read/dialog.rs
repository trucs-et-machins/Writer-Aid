//! The mark dialog: a kind and a note for a new mark, or changing, finishing or deleting
//! one. The text itself is never touched.

use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, Effect, ElementChild, Get, GetUntracked,
    IntoView, RwSignal, Set, Show, Signal, component, view,
};
use leptos::task::spawn_local;
use wa_api::{AddMark, DeleteMark, EditMark, MarkSpan, SetMarkDone};
use wa_domain::{MarkId, MarkKind};

use super::kinds::KindPick;
use super::select::Selected;
use super::story::SetupPick;
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::{AppState, lock, use_app};

/// What the dialog is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A passage to mark, and its text to show.
    New(Selected, String),
    /// A mark there is.
    Existing(MarkSpan),
}

/// Asks for a kind and a note; `on_done` runs after any change.
#[component]
pub fn MarkDialog(
    /// What it is about; `None` closes it.
    target: RwSignal<Option<Target>>,
    /// Called once a change is stored.
    on_done: Callback<()>,
    /// The kind offered first.
    first: MarkKind,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let kind = RwSignal::new(first);
    let note = RwSignal::new(String::new());
    let pays_off = RwSignal::new(None::<MarkId>);
    follow(target, open, (kind, note, pays_off));
    lock::keep(move || unsent(target.get_untracked()?, &note.get_untracked()));
    let existing = Signal::derive(move || matches!(target.get(), Some(Target::Existing(_))));
    let paying = Signal::derive(move || kind.get() == MarkKind::Payoff);
    let quote = move || match target.get() {
        Some(Target::New(_, quote)) => quote,
        Some(Target::Existing(_)) | None => String::new(),
    };
    let act = move |action: Action| {
        let Some(about) = target.get_untracked() else {
            return;
        };
        open.set(false);
        let chosen = (
            kind.get_untracked(),
            note.get_untracked(),
            pays_off.get_untracked(),
        );
        send(app, about, action, chosen, on_done);
    };
    let headline = move || {
        if existing.get() {
            "Mark"
        } else {
            "Mark this passage"
        }
    };
    view! {
        <Dialog open=open headline=headline icon="format_quote">
            <Show when=move || !existing.get()>
                <blockquote class="wa-markdialog__quote">{quote}</blockquote>
            </Show>
            <KindPick kind=kind same_family=existing />
            <SetupPick choice=pays_off shown=paying />
            <TextField label=move || note_label(kind.get()) value=note kind=FieldKind::Multiline />
            <div class="wa-dialog__actions">
                <Show when=move || existing.get()>
                    <Button variant=ButtonStyle::Text icon="delete" on:click=move |_| act(Action::Delete)>"Delete"</Button>
                    <Button variant=ButtonStyle::Text icon="check" on:click=move |_| act(Action::Done)>"Done"</Button>
                </Show>
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| act(Action::Save)>"Save"</Button>
            </div>
        </Dialog>
    }
}

/// What the note field is called: a setup's note is its label.
const fn note_label(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Setup => "Label: a few words",
        MarkKind::Fix
        | MarkKind::Cut
        | MarkKind::Check
        | MarkKind::Idea
        | MarkKind::Good
        | MarkKind::Payoff => "Note (optional)",
    }
}

/// Opens the dialog for each new target, filled in; clears the target once it closes.
fn follow(
    target: RwSignal<Option<Target>>,
    open: RwSignal<bool>,
    (kind, note, pays_off): (
        RwSignal<MarkKind>,
        RwSignal<String>,
        RwSignal<Option<MarkId>>,
    ),
) {
    Effect::new(move |_| match target.get() {
        Some(Target::New(..)) => {
            note.set(String::new());
            pays_off.set(None);
            open.set(true);
        },
        Some(Target::Existing(span)) => {
            kind.set(span.kind);
            note.set(span.note);
            pays_off.set(span.pays_off);
            open.set(true);
        },
        None => open.set(false),
    });
    Effect::new(move |_| {
        if !open.get() && target.get_untracked().is_some() {
            target.set(None);
        }
    });
}

/// The note about `target`, if the writer changed it since the dialog opened.
fn unsent(target: Target, note: &str) -> Option<String> {
    let before = match target {
        Target::New(..) => String::new(),
        Target::Existing(span) => span.note,
    };
    lock::changed(note, &before)
}

/// What the writer chose.
#[derive(Clone, Copy)]
enum Action {
    Save,
    Done,
    Delete,
}

/// Stores the change, then tells the reader.
fn send(
    app: AppState,
    about: Target,
    action: Action,
    (kind, note, pays_off): (MarkKind, String, Option<MarkId>),
    on_done: Callback<()>,
) {
    spawn_local(async move {
        let answer = match (about, action) {
            (Target::New(passage, _), _) => {
                let (page, from, to) = (passage.page, passage.from, passage.to);
                let call = AddMark {
                    page,
                    from,
                    to,
                    kind,
                    note,
                    pays_off,
                };
                app.call(&call).await.map(|_id| "Marked")
            },
            (Target::Existing(span), Action::Save) => {
                let call = EditMark {
                    id: span.id,
                    kind,
                    note,
                    pays_off,
                };
                app.call(&call).await.map(|()| "Mark saved")
            },
            (Target::Existing(span), Action::Done) => {
                let call = SetMarkDone {
                    id: span.id,
                    done: true,
                };
                app.call(&call)
                    .await
                    .map(|()| "Done. It stays in the queue under Done.")
            },
            (Target::Existing(span), Action::Delete) => app
                .call(&DeleteMark { id: span.id })
                .await
                .map(|()| "Mark deleted"),
        };
        match answer {
            Ok(said) => {
                app.toasts.show(said);
                on_done.run(());
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
