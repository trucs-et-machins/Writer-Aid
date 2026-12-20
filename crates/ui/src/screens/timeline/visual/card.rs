//! The card of what is pointed at (hover or long press): a scene's title, date, chapter,
//! characters and synopsis, or what a marker marks. It floats over the field, kept inside.

use leptos::prelude::{
    ClassAttribute, ElementChild, Get, GlobalAttributes, IntoAny, IntoView, StyleAttribute,
    WithValue, view,
};

use super::board::Board;
use super::input::Hit;
use super::model::Model;
use crate::screens::graph::card::place;
use crate::screens::graph::stage::phone;

/// The card, while something is pointed at.
pub fn card(board: Board) -> impl IntoView {
    move || {
        let (hit, point) = board.card.get()?;
        let size = board.stage.size.get();
        let (left, top) = place(point, size, phone());
        let style = format!("left: {left:.0}px; top: {top:.0}px");
        let body = board.model.with_value(|m| match hit {
            Hit::Scene(n) => scene(m, n).into_any(),
            Hit::Mark(n) => mark(m, n).into_any(),
        });
        Some(
            view! { <div class="wa-graph-card wa-vtl-card" role="tooltip" style=style>{body}</div> },
        )
    }
}

/// A scene: title, date, chapter, characters, synopsis.
fn scene(model: &Model, n: usize) -> Option<impl IntoView + use<>> {
    let block = model.blocks.get(n)?;
    let kind = model
        .group(block.chapter)
        .unwrap_or_else(|| "Scene".to_owned());
    let who = people(model, &block.people);
    let synopsis = (!block.synopsis.is_empty()).then(|| {
        view! { <p class="wa-graph-card__summary">{block.synopsis.clone()}</p> }
    });
    Some(view! {
        <p class="wa-graph-card__kind">{kind}</p>
        <p class="wa-graph-card__title">{block.title.clone()}</p>
        <p class="wa-graph-card__facts">{block.when.clone()}</p>
        {(!who.is_empty()).then(|| view! { <p class="wa-vtl-card__who">{who}</p> })}
        {synopsis}
    })
}

/// A marker: what it marks, on whose lane, and when.
fn mark(model: &Model, n: usize) -> impl IntoView + use<> {
    let found = model.markers.get(n);
    let title = found.map_or_default(|m| m.title.clone());
    let detail = found.map_or_default(|m| m.detail.clone());
    let whose = found
        .and_then(|m| model.people.get(m.person))
        .map_or_default(|p| p.title.clone());
    view! {
        <p class="wa-graph-card__kind">{whose}</p>
        <p class="wa-graph-card__title">{title}</p>
        <p class="wa-graph-card__facts">{detail}</p>
    }
}

/// "Iris, Maren and Corvin".
pub fn people(model: &Model, who: &[usize]) -> String {
    let names: Vec<&str> = who
        .iter()
        .filter_map(|n| model.people.get(*n).map(|p| p.title.as_str()))
        .collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
