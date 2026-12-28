//! The history as a list: the value before any change, then each change with its date, its
//! menu, and a note when the scene it came from is on another day now.

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, CollectView, ElementChild, Get, GetValue,
    GlobalAttributes, IntoView, Set, With, WithUntracked, component, view,
};
use wa_domain::FieldChange;

use super::super::changes::act::{Fact, Since};
use super::super::changes::{Moved, fits, known, moved};
use super::History;
use super::draft::Purpose;
use super::since::only_day;
use crate::components::{Button, ButtonStyle, Menu, MenuItem};
use crate::platform::focus;
use crate::state::{AppState, use_app};

/// A change taken away, and where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    /// Its place in story order.
    pub at: usize,
    /// The change, exactly.
    pub change: FieldChange,
}

/// What the last action led to, told in the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// Nothing to tell.
    Nothing,
    /// A change was removed; it can be put back.
    Removed(Box<Removed>),
    /// Nothing was saved: the fact changed elsewhere since the writer saw it.
    Stale,
}

/// The list.
#[component]
pub fn Rows(
    /// The dialog it is in.
    history: History,
) -> impl IntoView {
    let rows = move || {
        let fact = history.fact();
        let changes = fact.changes.iter().enumerate();
        let changes = changes.map(|(at, change)| row(history, &fact, at, change));
        changes.collect_view()
    };
    view! {
        <ol class="wa-facts__rows">
            {move || first_row(history)}
            {rows}
        </ol>
        <div role="status">{move || undo_row(history)}</div>
        <div class="wa-facts__more">
            <Button variant=ButtonStyle::Text icon="add" class="wa-facts__add" on:click=move |_| history.ask(Purpose::Add)>"Add a change"</Button>
        </div>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| history.open.set(false)>"Close"</Button>
        </div>
    }
}

/// What holds before any change.
fn first_row(history: History) -> impl IntoView {
    let app = use_app();
    let start = history.fact().start;
    let value = app.titles.with(|titles| known(start.as_ref(), titles));
    view! {
        <li class="wa-facts__row">
            <span class="wa-facts__text">
                <span class="wa-facts__date">"Before any change"</span>
                <span class="wa-facts__value">{value}</span>
            </span>
            <Menu label="More about the value before any change">
                <MenuItem icon="edit" label="Edit" on:click=move |_| history.ask(Purpose::Start) />
            </Menu>
        </li>
    }
}

/// One change.
fn row(history: History, fact: &Fact, at: usize, change: &FieldChange) -> impl IntoView + use<> {
    let app = use_app();
    let value = app
        .titles
        .with(|titles| known(change.value.as_ref(), titles));
    let when = history.calendar.with(|calendar| change.from.name(calendar));
    let seen = fact.clone();
    let note = history
        .timeline
        .with(|line| moved(change, line.as_deref().unwrap_or_default()))
        .map(|to| note(history, fact, (at, change), &to));
    let label = format!("More about the change on {when}");
    let remove = Callback::new(move |()| remove(app, history, &seen, at));
    view! {
        <li class="wa-facts__row">
            <span class="wa-facts__text">
                <span class="wa-facts__date">{when}</span>
                <span class="wa-facts__value">{value}</span>
                {note}
            </span>
            <Menu label=label>
                <MenuItem icon="edit" label="Edit" on:click=move |_| history.ask(Purpose::Edit(at)) />
                <MenuItem icon="delete" label="Remove" danger=true on:click=move |_| leptos::prelude::Callable::run(&remove, ()) />
            </Menu>
        </li>
    }
}

/// "The fire · that scene is now 12 Ember 313", with the new date to take if it fits.
fn note(
    history: History,
    fact: &Fact,
    (at, change): (usize, &FieldChange),
    to: &Moved,
) -> impl IntoView + use<> {
    let app = use_app();
    let (seen, held) = (fact.clone(), change.clone());
    let one = only_day(&to.date);
    let label = if one.is_some() {
        "Use the new date"
    } else {
        "Use the new date…"
    };
    let take = move |_| match &one {
        Some(day) => {
            let since = Since {
                at: day.clone(),
                scene: held.scene,
            };
            let _saved: bool = history.save(app, &seen, |now| {
                now.edit(at, since, held.value.clone(), None)
            });
        },
        None => ask_day(history, at, &held),
    };
    let offered = fits(fact, at, &to.date);
    view! {
        <span class="wa-facts__note">{format!("{} · that scene is now {}", to.title, to.when)}</span>
        {offered.then(|| view! {
            <Button variant=ButtonStyle::Tonal class="wa-facts__take" on:click=take>{label}</Button>
        })}
    }
}

/// Opens the form on change `at`, its scene picked and no day yet.
fn ask_day(history: History, at: usize, held: &FieldChange) {
    history.ask(Purpose::Edit(at));
    history.timeline.with_untracked(|line| {
        let entries = line.as_deref().unwrap_or_default();
        let scene = entries
            .iter()
            .find(|entry| Some(entry.page.id) == held.scene);
        if let Some(scene) = scene {
            history.form.get_value().follow_scene(scene);
        }
    });
}

fn remove(app: AppState, history: History, seen: &Fact, at: usize) {
    let mut gone = None;
    let saved = history.save(app, seen, |fact| {
        let (left, change) = fact.remove(at).ok_or("There is no such change.")?;
        gone = Some(Removed { at, change });
        Ok(left)
    });
    if saved {
        history
            .news
            .set(gone.map_or(News::Nothing, |gone| News::Removed(Box::new(gone))));
        focus::later(".wa-facts__undo".to_owned());
    }
}

/// "Change removed" and Undo, which puts back exactly that change.
fn undo_row(history: History) -> Option<impl IntoView> {
    let app = use_app();
    let News::Removed(gone) = history.news.get() else {
        return None;
    };
    let undo = move |_| {
        let Removed { at, change } = (*gone).clone();
        let now = leptos::prelude::untrack(|| history.fact());
        if history.save(app, &now, |fact| Ok(fact.restore(at, change))) {
            history.list();
        }
    };
    Some(view! {
        <p class="wa-facts__removed">
            "Change removed"
            <Button variant=ButtonStyle::Text class="wa-facts__undo" on:click=undo>"Undo"</Button>
        </p>
    })
}
