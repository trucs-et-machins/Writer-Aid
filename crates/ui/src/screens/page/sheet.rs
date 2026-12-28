//! The sheet of a story-bible page (character, place, lore).
//!
//! The template's fields sit above the text, edited in place and saved with the metadata.
//! The sheet folds down to its header, and stays folded from page to page until unfolded.

pub mod as_of;
pub mod changes;
pub mod fact;
pub mod field;
pub mod find;
pub mod history;
pub mod links;
pub mod place;
pub mod then;

use leptos::either::Either;
use leptos::prelude::{
    AddAnyAttr, ArcRwSignal, AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild,
    Get, GlobalAttributes, IntoAny, IntoView, Memo, Set, StoredValue, Update, UpdateValue, With,
    component, view,
};
use leptos_router::hooks::use_location;
use wa_domain::{Behavior, FieldDef, TemplateSpec, builtin};

use self::as_of::AsOf;
use self::changes::first_choice;
use self::fact::FactField;
use self::history::{History, HistoryDialog, asked, asked_form};
use super::session::PageState;
use super::text::{initials, shown_title};
use crate::components::{Icon, IconButton, aria_bool};
use crate::state::{AppState, lock, use_app};

thread_local! {
    static OPEN: ArcRwSignal<bool> = ArcRwSignal::new(true);
}

fn open() -> bool {
    OPEN.with(Get::get)
}

fn toggle() {
    OPEN.with(|open| open.update(|open| *open = !*open));
}

/// The sheet, for pages whose kind is a story-bible kind with fields.
#[component]
pub fn Sheet(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let spec = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .and_then(|view| view.template.clone())
                .filter(|spec| spec.behavior == Behavior::Bible && !spec.fields.is_empty())
        })
    });
    let asked = as_of::asked();
    let bible = Memo::new(move |_| {
        let behavior = |view: &wa_api::PageView| view.template.as_ref().map(|it| it.behavior);
        state
            .view
            .with(|view| view.as_ref().and_then(behavior) == Some(Behavior::Bible))
    });
    move || match asked.get().filter(|_| bible.get()) {
        Some(scene) => Some(Either::Left(view! { <AsOf state=state scene=scene /> })),
        None => spec
            .get()
            .map(|spec| Either::Right(view! { <Card state=state spec=spec /> })),
    }
}

#[component]
fn Card(state: PageState, spec: TemplateSpec) -> impl IntoView {
    let person = spec.kind.as_str() == builtin::CHARACTER;
    let icon = spec.icon.clone();
    let app = use_app();
    let history = History::new(app, state);
    follow_address(app, history, spec.fields.clone());
    let fields = spec
        .fields
        .into_iter()
        .map(|def| view! { <FactField def=def history=history /> })
        .collect_view();
    view! {
        <section class="wa-card wa-card--outlined wa-sheet-card" aria-label="Sheet">
            <header class="wa-sheet-card__header">
                <span class="wa-avatar wa-avatar--lg" aria-hidden="true">
                    {move || {
                        if person {
                            initials(&state.meta.with(|meta| meta.title.clone())).into_any()
                        } else {
                            view! { <Icon name=icon.clone() /> }.into_any()
                        }
                    }}
                </span>
                <div class="wa-sheet-card__heading">
                    <h2 class="wa-card__title">{move || state.meta.with(|meta| shown_title(&meta.title))}</h2>
                    <p class="wa-card__subtitle">{move || subtitle(app, state)}</p>
                </div>
                <IconButton
                    icon="expand_more"
                    label=move || if open() { "Fold the sheet" } else { "Unfold the sheet" }
                    class="wa-sheet-card__fold"
                    attr:aria-expanded=move || aria_bool(open())
                    on:click=move |_| toggle()
                />
            </header>
            <div class="wa-sheet-card__fields" hidden=move || !open()>{fields}</div>
            <HistoryDialog history=history />
        </section>
    }
}

/// The first chosen option, with what it becomes, and the synopsis: "Protagonist · Junior
/// archivist".
fn subtitle(app: AppState, state: PageState) -> String {
    state.meta.with(|meta| {
        let choice = app.titles.with(|titles| first_choice(meta, titles));
        let synopsis = Some(meta.synopsis.trim().to_owned()).filter(|text| !text.is_empty());
        [choice, synopsis]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    })
}

/// Opens the history the address asks for (`?facts=<field key>`) once its page is on screen,
/// and closes the one of a page that is left.
fn follow_address(app: AppState, history: History, fields: Vec<FieldDef>) {
    let location = use_location();
    Effect::new(move |_| {
        let (path, search) = (location.pathname.get(), location.search.get());
        let id = history.state.id.get();
        let key = id.and_then(|id| asked(&path, &search, id));
        let def = key.and_then(|key| fields.iter().find(|def| def.key.as_str() == key));
        if let Some(def) = def {
            history.show(app, def.clone());
        } else {
            if let Some(typed) = history.typing() {
                lock::file(app, typed);
            }
            history.open.set(false);
        }
    });
    let waiting = StoredValue::new(asked_form(&crate::start::search()));
    Effect::new(move |_| {
        let ready = history.open.get() && history.timeline.with(Option::is_some);
        let form = ready.then(|| waiting.try_update_value(Option::take).flatten());
        if let Some(purpose) = form.flatten() {
            history.ask(purpose);
        }
    });
}
