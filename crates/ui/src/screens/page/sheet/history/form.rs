//! The form that adds or edits one change, or the value before any. What it holds outlives
//! the dialog's view; its text goes to the Inbox when the app locks (`History::new`).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GetValue, GlobalAttributes, IntoView, OnAttribute, PropAttribute, RwSignal, Set, Show, With,
    WithUntracked, component, event_target_checked, view,
};
use wa_api::TimelineEntry;
use wa_domain::{FieldType, FieldValue};

use super::super::changes::act::{Fact, Since};
use super::super::changes::{known, line};
use super::super::place::{Place, ValueInput};
use super::History;
use super::draft::{Back, Draft, Purpose, follow, near, offers_later};
use super::rows::News;
use super::since::{When, WhenPicker};
use crate::components::{Button, ButtonStyle, next_id};
use crate::state::{lock, use_app};

/// The parts of the form. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// The fact as the writer saw it when it opened.
    seen: RwSignal<Fact>,
    /// The value there is now holds only later.
    later: RwSignal<bool>,
    when: When,
    then: RwSignal<Option<FieldValue>>,
    wrong: RwSignal<bool>,
    /// It goes back again.
    returns: RwSignal<bool>,
    back: When,
}

impl Form {
    /// Nothing in it.
    pub fn new() -> Self {
        Self {
            seen: RwSignal::new(Fact::default()),
            later: RwSignal::new(false),
            when: When::new(),
            then: RwSignal::new(None),
            wrong: RwSignal::new(false),
            returns: RwSignal::new(false),
            back: When::new(),
        }
    }

    /// Fills it for `purpose` on `fact`.
    pub fn load(self, purpose: Purpose, fact: &Fact, scenes: &[TimelineEntry]) {
        let held = match purpose {
            Purpose::Edit(at) => fact.changes.get(at),
            Purpose::Add | Purpose::Start => None,
        };
        let since = held.map(|change| Since {
            at: change.from.clone(),
            scene: change.scene,
        });
        let near = near(fact, scenes.first().map(|entry| &entry.date.start));
        let any = !scenes.is_empty();
        self.when.load(since.as_ref(), near.clone(), any);
        self.back.load(None, near, any);
        self.later.set(false);
        self.wrong.set(false);
        self.returns.set(false);
        self.then.set(match purpose {
            Purpose::Start => fact.start.clone(),
            Purpose::Add | Purpose::Edit(_) => held.and_then(|change| change.value.clone()),
        });
        self.seen.set(fact.clone());
    }

    /// Puts the change at the day its scene has now, or asks which one if there are several.
    pub fn follow_scene(self, scene: &TimelineEntry) {
        self.when.pick(Some(scene));
    }

    /// The form as it stands (tracked).
    pub fn draft(self, purpose: Purpose) -> Draft {
        Draft {
            purpose,
            later: self.later.get(),
            since: self.when.since(),
            then: self.then.get(),
            wrong: self.wrong.get(),
            back: match (self.returns.get(), self.back.since()) {
                (false, _) => Back::Never,
                (true, None) => Back::Unsaid,
                (true, Some(since)) => Back::On(since),
            },
        }
    }

    /// The text typed and not saved.
    pub fn unsent(self) -> Option<String> {
        let Some(FieldValue::Text(typed)) = self.then.get_untracked() else {
            return None;
        };
        let known = self.seen.with_untracked(|seen| {
            seen.values()
                .any(|value| matches!(value, FieldValue::Text(held) if *held == typed))
        });
        (!known).then(|| lock::changed(&typed, "")).flatten()
    }
}

impl Default for Form {
    fn default() -> Self {
        Self::new()
    }
}

/// Saves the form; back to the list if it went through. If the fact changed meanwhile it
/// stays open on the fact as it is now.
fn submit(app: crate::state::AppState, history: History) {
    let Some(purpose) = history.purpose.get_untracked() else {
        return;
    };
    let form = history.form.get_value();
    let seen = form.seen.get_untracked();
    let draft = leptos::prelude::untrack(|| form.draft(purpose));
    if history.save(app, &seen, |fact| draft.act(fact)) {
        history.list();
    } else {
        let now = leptos::prelude::untrack(|| history.fact());
        history.purpose.set(Some(follow(purpose, &seen, &now)));
        form.seen.set(now);
    }
}

/// The form, for as long as the history has a purpose for it.
#[component]
pub fn FormView(
    /// The dialog it is in.
    history: History,
) -> impl IntoView {
    let app = use_app();
    let form = history.form.get_value();
    let purpose = move || history.purpose.get().unwrap_or(Purpose::Start);
    let first = move || purpose() == Purpose::Start;
    let asks = move || form.seen.with(|seen| offers_later(purpose(), seen));
    let problem = move || {
        let seen = form.seen.get();
        form.draft(purpose()).act(seen).err()
    };
    let title = move || match purpose() {
        Purpose::Add => "Add a change",
        Purpose::Edit(_) => "Edit this change",
        Purpose::Start => "Before any change",
    };
    view! {
        <h3 class="wa-facts__title">{title}</h3>
        {move || history.news.with(|news| *news == News::Stale).then(|| as_it_is(history))}
        <Show when=asks><Choices history=history /></Show>
        <Show when=move || !first()>
            <WhenPicker history=history when=form.when label="When" />
        </Show>
        <Show when=move || !(asks() && form.later.get())><Value history=history /></Show>
        <Show when=move || !first()><Return history=history /></Show>
        <p class="wa-facts__note" role="status">{move || problem().unwrap_or("")}</p>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| history.list()>"Cancel"</Button>
            <Button variant=ButtonStyle::Filled attr:disabled=move || problem().is_some() on:click=move |_| submit(app, history)>"Save"</Button>
        </div>
    }
}

/// The fact as it is now, for a form opened on an older one.
fn as_it_is(history: History) -> impl IntoView {
    let app = use_app();
    let fact = history.fact();
    let lines = app.titles.with(|titles| {
        let start = format!("Before any change: {}", known(fact.start.as_ref(), titles));
        let later = fact.changes.iter();
        let later = later.map(|change| history.calendar.with(|named| line(change, named, titles)));
        core::iter::once(start).chain(later).collect::<Vec<_>>()
    });
    let lines = lines.into_iter().map(|line| view! { <li>{line}</li> });
    view! { <ul class="wa-facts__now" aria-label="As it is now">{lines.collect_view()}</ul> }
}

/// "blue" is true: at first, or only from a later date.
#[component]
fn Choices(history: History) -> impl IntoView {
    let app = use_app();
    let later = history.form.get_value().later;
    let name = next_id("fact-holds");
    let (group, other) = (name.clone(), name);
    let label = next_id("fact-true");
    let labelled = label.clone();
    let words = move || {
        let fact = history.form.get_value().seen.get();
        app.titles
            .with(|titles| format!("“{}” is true", known(fact.start.as_ref(), titles)))
    };
    view! {
        <div role="radiogroup" aria-labelledby=labelled>
            <p class="wa-facts__value" id=label>{words}</p>
            <label class="wa-check">
                <input type="radio" class="wa-check__box" name=group prop:checked=move || !later.get() on:change=move |_| later.set(false) />
                "at first, then it changes"
            </label>
            <label class="wa-check">
                <input type="radio" class="wa-check__box" name=other prop:checked=move || later.get() on:change=move |_| later.set(true) />
                "only from a later date"
            </label>
        </div>
    }
}

/// What it becomes, or what holds before any change, in the field's own input.
#[component]
fn Value(history: History) -> impl IntoView {
    let form = history.form.get_value();
    let place = Place::held(form.then, form.wrong);
    let def = history.def.get_untracked();
    let start = history.purpose.get_untracked() == Some(Purpose::Start);
    let label = if start { "At first" } else { "Then" };
    def.map(|def| {
        let chips = !matches!(def.ty, FieldType::Text | FieldType::Number);
        view! {
            <div class="wa-facts__then">
                <ValueInput place=place ty=def.ty label=label.to_owned() help="Nothing known".to_owned() />
                {chips.then(|| view! { <p class="wa-facts__note">"Choose nothing if nothing is known."</p> })}
            </div>
        }
    })
}

/// "and back again on…", with its own date.
#[component]
fn Return(history: History) -> impl IntoView {
    let returns = history.form.get_value().returns;
    view! {
        <label class="wa-check">
            <input type="checkbox" class="wa-check__box" prop:checked=move || returns.get()
                on:change=move |event| returns.set(event_target_checked(&event)) />
            "and back again on…"
        </label>
        <Show when=move || returns.get()>
            <WhenPicker history=history when=history.form.get_value().back label="Back again" />
        </Show>
    }
}
