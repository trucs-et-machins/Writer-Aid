//! The compared text: passages, folds and the buttons on them, drawn in parts so a long scene
//! never holds the interface up.

use core::time::Duration;

use leptos::either::{Either, EitherOf3};
use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, CollectView, ElementChild, GlobalAttributes,
    IntoView, OnAttribute, RwSignal, Set, Show, StoredValue, Update, With, WithUntracked,
    WithValue, component, set_timeout, view,
};
use wa_domain::{Change, Passage, Span};

use super::actions::{Done, bring_back};
use super::load::Shown;
use super::passage::{anchor, passage};
use super::plan::{Row, rows};
use super::stay::Stay;
use super::{jump, words};
use crate::components::{Button, ButtonStyle, Icon};
use crate::state::use_app;

/// How many rows are drawn at a time.
const PART: usize = 60;

/// Everything a row needs.
#[derive(Clone, Copy)]
struct Draw {
    shown: StoredValue<Shown>,
    /// Where the passages brought back stand in the snapshot: these are labelled.
    pinned: StoredValue<Vec<Span>>,
    /// Brings the passage with this number back.
    bring: Callback<usize>,
    /// The folds the reader opened, by their first passage.
    opened: RwSignal<Vec<usize>>,
}

/// The passages of `shown`, with those just brought back or taken out kept in view.
#[component]
pub fn Text(
    /// The comparison.
    shown: Shown,
    /// What was brought back or taken out.
    done: Done,
    /// The folds the reader opened, by their first passage.
    opened: RwSignal<Vec<usize>>,
    /// The passage the reader went to last.
    at: RwSignal<Option<usize>>,
    /// How many parts are drawn: kept over a new comparison, so the page does not jump.
    drawn: RwSignal<usize>,
) -> impl IntoView {
    let pinned = StoredValue::new(done.places());
    let all = rows(&shown.found.text.passages, &done.kept());
    let stay = done
        .take_shown()
        .and_then(Stay::spot)
        .and_then(|place| shown_at(&shown.found.text.passages, place));
    if let Some(stay) = stay {
        at.set(Some(stay));
        jump::go(stay);
    }
    let app = use_app();
    let shown = StoredValue::new(shown);
    let bring = Callback::new(move |index| {
        shown.with_value(|shown| bring_back(app, done, shown.picked, &shown.found, index));
    });
    let draw = Draw {
        shown,
        pinned,
        bring,
        opened,
    };
    let parts: Vec<Vec<Row>> = all.chunks(PART).map(<[Row]>::to_vec).collect();
    more(drawn, parts.len());
    parts
        .into_iter()
        .enumerate()
        .map(|(number, part)| {
            let part = StoredValue::new(part);
            view! {
                <Show when=move || { drawn.with(|drawn| *drawn > number) }>
                    {part.with_value(|part| part.iter().map(|row| line(draw, *row)).collect_view())}
                </Show>
            }
        })
        .collect_view()
}

/// The passage that stood at `place` in the snapshot, where its words are shown.
fn shown_at(passages: &[Passage], place: Span) -> Option<usize> {
    let is = |it: &Passage| it.was == Some(place) && !matches!(it.change, Change::MovedAway(_));
    passages.iter().position(is)
}

/// Lets one part after the other be drawn, each in a turn of its own.
fn more(ready: RwSignal<usize>, parts: usize) {
    if ready.try_with_untracked(|ready| *ready < parts) == Some(true) {
        set_timeout(
            move || {
                ready.try_update(|ready| *ready += 1);
                more(ready, parts);
            },
            Duration::ZERO,
        );
    }
}

fn line(draw: Draw, row: Row) -> impl IntoView {
    match row {
        Row::Passage(index) => Either::Left(one(draw, index)),
        Row::Fold(from, to) => Either::Right(fold(draw, from, to)),
    }
}

/// The line for folded passages; a press shows them.
fn fold(draw: Draw, from: usize, to: usize) -> impl IntoView {
    let open = move || draw.opened.with(|opened| opened.contains(&from));
    view! {
        <Show
            when=open
            fallback=move || view! {
                <button type="button" class="wa-compare__fold" on:click=move |_| draw.opened.update(|opened| opened.push(from))>
                    <Icon name="expand_more" />
                    {words::folded(to - from)}
                </button>
            }
        >
            {(from..to).map(|index| one(draw, index)).collect_view()}
        </Show>
    }
}

/// One passage, or the line that says where it moved to.
fn one(draw: Draw, index: usize) -> impl IntoView {
    draw.shown.with_value(|shown| {
        let passages = &shown.found.text.passages;
        let Some(it) = passages.get(index) else {
            return EitherOf3::A(());
        };
        if let Change::MovedAway(to) = it.change {
            let said = words::moved_away(index, to, passages.get(to));
            return EitherOf3::B(view! {
                <p id=anchor(index) class="wa-compare__away" tabindex="-1">
                    {said}
                    <Button variant=ButtonStyle::Text on:click=move |_| jump::go(to)>"Go there"</Button>
                </p>
            });
        }
        let back = it.change == Change::Same
            && it
                .was
                .is_some_and(|was| draw.pinned.with_value(|pinned| pinned.contains(&was)));
        let can = shown.found.back.binary_search(&index).is_ok();
        let does = words::back(it);
        let icon = words::back_icon(it);
        let button = can.then(|| {
            view! {
                <Button variant=ButtonStyle::Outlined icon=icon class="wa-compare__back" on:click=move |_| draw.bring.run(index)>
                    {does}
                </Button>
            }
        });
        EitherOf3::C(passage(index, it, back, button))
    })
}
