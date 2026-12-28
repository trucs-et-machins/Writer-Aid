//! When a change holds from: a dated scene, whose day it copies, or a date. A scene over
//! several days asks which day.

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, OnAttribute, PropAttribute, RwSignal, Set, Show, With, WithUntracked, component,
    event_target_value, view,
};
use wa_api::TimelineEntry;
use wa_domain::{PageId, StoryDate, StoryMoment};

use super::super::super::details::when::field::MomentField;
use super::super::super::text::shown_title;
use super::super::changes::act::Since;
use super::super::changes::{MISSING, days};
use super::History;
use crate::components::Segmented;
use crate::state::use_app;

/// The most days a scene may cover for its days to be listed.
const LISTED: usize = 366;

/// The part of the form that says when.
#[derive(Clone, Copy, Debug)]
pub struct When {
    /// Said with a scene, not a date.
    pub by_scene: RwSignal<bool>,
    /// The scene.
    pub scene: RwSignal<Option<PageId>>,
    /// The day of that scene, once there is no doubt.
    pub day: RwSignal<Option<StoryMoment>>,
    /// The date.
    pub date: RwSignal<StoryMoment>,
}

impl When {
    /// Nothing said.
    pub fn new() -> Self {
        Self {
            by_scene: RwSignal::new(true),
            scene: RwSignal::new(None),
            day: RwSignal::new(None),
            date: RwSignal::new(StoryMoment::on(0)),
        }
    }

    /// Shows `since`, or nothing said yet: a scene to pick if `scenes`, and `near` as the date.
    pub fn load(self, since: Option<&Since>, near: StoryMoment, scenes: bool) {
        let scene = since.and_then(|since| since.scene);
        let at = since.map(|since| since.at.clone());
        self.by_scene
            .set(scene.is_some() || (since.is_none() && scenes));
        self.scene.set(scene);
        self.day.set(at.clone().filter(|_| scene.is_some()));
        self.date.set(at.unwrap_or(near));
    }

    /// Takes `scene`, and its day if it covers only one.
    pub fn pick(self, scene: Option<&TimelineEntry>) {
        self.scene.set(scene.map(|entry| entry.page.id));
        self.day.set(scene.and_then(|entry| only_day(&entry.date)));
        if let Some(entry) = scene {
            self.date.set(entry.date.start.clone());
        }
    }

    /// What is said, once it is enough (tracked).
    pub fn since(self) -> Option<Since> {
        if self.by_scene.get() {
            let scene = self.scene.get()?;
            let at = self.day.get()?;
            Some(Since {
                at,
                scene: Some(scene),
            })
        } else {
            Some(Since {
                at: self.date.get(),
                scene: None,
            })
        }
    }
}

impl Default for When {
    fn default() -> Self {
        Self::new()
    }
}

/// The day of a scene, if it covers only one.
pub fn only_day(date: &StoryDate) -> Option<StoryMoment> {
    (date.start.day == date.last_day()).then(|| date.start.clone())
}

/// The days of a scene over several: the first with its time, the others without. `None` when
/// there are too many to list.
pub fn each_day(date: &StoryDate) -> Option<Vec<StoryMoment>> {
    let later = days(date).skip(1).take(LISTED).map(StoryMoment::on);
    let all: Vec<StoryMoment> = core::iter::once(date.start.clone()).chain(later).collect();
    (all.len() <= LISTED).then_some(all)
}

/// The dated scene `id`, as the history knows it (tracked).
fn entry(history: History, id: Option<PageId>) -> Option<TimelineEntry> {
    history.timeline.with(|line| {
        let line = line.as_ref()?;
        line.iter().find(|entry| Some(entry.page.id) == id).cloned()
    })
}

/// A scene or a date.
#[component]
pub fn WhenPicker(
    /// The dialog it is in.
    history: History,
    /// What it edits.
    when: When,
    /// What it is called: "When", "And back on".
    label: &'static str,
) -> impl IntoView {
    let how = vec![(true, "In a scene"), (false, "On a date")];
    view! {
        <div class="wa-facts__when" role="group" aria-label=label>
            <span class="wa-sheet-field__label">{label}</span>
            <Segmented label=label options=how selected=when.by_scene on_select=move |by| when.by_scene.set(by) />
            {move || if when.by_scene.get() {
                Either::Left(view! { <ScenePicker history=history when=when /> })
            } else {
                Either::Right(view! {
                    <MomentField moment=when.date calendar=history.calendar label="Date" with_time=true />
                })
            }}
        </div>
    }
}

/// The dated scenes in story order, then the day when a scene covers several.
#[component]
fn ScenePicker(history: History, when: When) -> impl IntoView {
    let pick = move |event| {
        let id = event_target_value(&event).parse::<PageId>().ok();
        let found = history.timeline.with_untracked(|line| {
            let line = line.as_ref()?;
            line.iter().find(|entry| Some(entry.page.id) == id).cloned()
        });
        when.pick(found.as_ref());
    };
    let empty = move || {
        history
            .timeline
            .with(|line| line.as_ref().is_some_and(Vec::is_empty))
    };
    let reads = move || {
        let calendar = history.calendar;
        when.day
            .with(|at| at.as_ref().map(|at| calendar.with(|named| at.name(named))))
    };
    view! {
        <select class="wa-sheet-field__input" aria-label="Scene" on:change=pick>
            <option value="" disabled=true prop:selected=move || when.scene.with(Option::is_none)>"Pick a scene"</option>
            {move || gone(history, when)}
            {move || options(history, when)}
        </select>
        <Show when=empty>
            <p class="wa-facts__note">"No scene has a date yet. Give one a date, or use a date here."</p>
        </Show>
        {move || several_days(history, when)}
        <p class="wa-facts__note">{reads}</p>
    }
}

/// Each dated scene with its date.
fn options(history: History, when: When) -> impl IntoView {
    history.timeline.get().unwrap_or_default().into_iter().map(|entry| {
        let id = entry.page.id;
        let name = format!("{} · {}", shown_title(&entry.page.title), entry.when);
        view! { <option value=id.to_string() prop:selected=move || when.scene.get() == Some(id)>{name}</option> }
    }).collect_view()
}

/// The scene of an edited change that has no date any more, or is not here.
fn gone(history: History, when: When) -> Option<impl IntoView> {
    let app = use_app();
    let id = when.scene.get()?;
    let known = history.timeline.with(Option::is_some);
    (known && entry(history, Some(id)).is_none()).then(|| {
        let title = app.titles.with(|titles| {
            let found = titles.iter().find(|entry| entry.id == id)?;
            Some(format!("{} (no date now)", shown_title(&found.title)))
        });
        let name = title.unwrap_or_else(|| MISSING.to_owned());
        view! { <option value=id.to_string() selected=true>{name}</option> }
    })
}

/// The days of a scene over several; none is chosen for the writer.
fn several_days(history: History, when: When) -> Option<impl IntoView> {
    let scene = entry(history, when.scene.get())?;
    if only_day(&scene.date).is_some() {
        return None;
    }
    let Some(all) = each_day(&scene.date) else {
        return Some(Either::Left(view! {
            <p class="wa-facts__note">"This covers more than a year. Use a date instead."</p>
        }));
    };
    let days = all.clone();
    let pick = move |event| {
        let at = event_target_value(&event).parse::<usize>().ok();
        when.day.set(at.and_then(|at| days.get(at).cloned()));
    };
    let options = all.into_iter().enumerate().map(|(n, at)| {
        let name = history.calendar.with(|calendar| at.name(calendar));
        let day = at.day;
        let chosen = move || {
            when.day
                .with(|picked| picked.as_ref().is_some_and(|picked| picked.day == day))
        };
        view! { <option value=n.to_string() prop:selected=chosen>{name}</option> }
    });
    let outside = !when
        .day
        .get_untracked()
        .is_some_and(|at| days_hold(&scene.date, &at));
    Some(Either::Right(view! {
        <select class="wa-sheet-field__input" aria-label="Which day of the scene" on:change=pick>
            <option value="" disabled=true selected=outside>"Which day of the scene?"</option>
            {options.collect_view()}
        </select>
    }))
}

fn days_hold(date: &StoryDate, at: &StoryMoment) -> bool {
    days(date).contains(&at.day)
}

#[cfg(test)]
mod tests;
