//! The visual timeline (`/timeline/visual`).
//!
//! Story time as an axis in the vault's own calendar, scenes as blocks on their dates (a range is a long block) coloured by chapter or
//! part, one lane per character with lines across their absences, and markers for births,
//! deaths, relationship days and continuity findings. Undated scenes wait in a tray.
//!
//! Time runs across on wide windows and down on phones (lanes as columns: "All scenes" and
//! one character picked at the foot). `?from=<id>` puts the "Today in the story" cursor on
//! that scene (from a page's details); `?open=<id>` opens a scene or character beside.

pub mod axis;
pub mod board;
pub mod card;
pub mod draw;
pub mod field;
pub mod input;
pub mod lanes;
pub mod listen;
pub mod marks;
pub mod model;
pub mod place;
pub mod pointer;
pub mod rows;
pub mod side;
pub mod stage;
pub mod ticks;
pub mod tray;

use std::sync::Arc;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_location;
use wa_api::{GetStoryBoard, StoryBoard};
use wa_domain::PageId;

use self::board::{Board, Open};
use self::field::Field;
use self::lanes::dialog;
use self::model::Model;
use self::side::side;
use self::tray::tray;
use super::memory::{self, Colour, Mode};
use super::switch::ViewSwitch;
use crate::components::{Button, ButtonStyle, EmptyState, IconButton, Segmented, TopBar};
use crate::screens::graph::stage::phone;
use crate::screens::page::page_id;
use crate::screens::search::kit::{page_href, param};
use crate::state::use_app;

/// Colour choices.
const COLOURS: [(Colour, &str); 2] = [(Colour::Chapter, "Chapters"), (Colour::Part, "Parts")];

/// The visual timeline screen.
#[component]
pub fn VisualScreen() -> impl IntoView {
    let app = use_app();
    let search = use_location().search.get_untracked();
    let asked = |key: &str| {
        let raw = param(&search, key)?;
        page_id(&raw)
    };
    let (from, open) = (asked("from"), asked("open"));
    let found = RwSignal::new(None::<StoryBoard>);
    spawn_local(async move {
        match app.call(&GetStoryBoard).await {
            Ok(board) => found.set(Some(board)),
            Err(error) => app.toasts.error(&error),
        }
    });
    let body = move || match found.get() {
        None => EitherOf3::A(view! {
            <div class="wa-vtl-bar"><ViewSwitch mode=Mode::Visual /></div>
            <p class="wa-graph__note">"Opening the timeline…"</p>
        }),
        Some(board) if board.scenes.is_empty() => EitherOf3::B(view! {
            <div class="wa-vtl-bar"><ViewSwitch mode=Mode::Visual /></div>
            <EmptyState
                icon="calendar_view_week"
                title="Nothing on the timeline yet"
                body="Give a scene a story date in its details, and it shows here on its day."
            >
                <a class="wa-btn wa-btn--tonal" href="/timeline/calendar">"Set up a calendar"</a>
            </EmptyState>
        }),
        Some(board) => EitherOf3::C(drawn(board, from, open)),
    };
    let back = from.map_or_else(|| "/binder".to_owned(), page_href);
    view! {
        <TopBar title="Timeline" overline="Story order" back=back>
            <IconButton icon="check" label="Continuity" href="/continuity" />
            <IconButton icon="settings" label="Story calendar" href="/timeline/calendar" />
        </TopBar>
        <div class="wa-pane__body wa-graph wa-vtl-screen">
            {body}
        </div>
    }
}

/// The timeline once read: its tools, the field, the panel and the tray.
fn drawn(found: StoryBoard, from: Option<PageId>, open: Option<PageId>) -> impl IntoView {
    let mut model = Model::new(found);
    model.today = from.and_then(|id| model.block_of(id));
    let model = Arc::new(model);
    let kept = memory::kept().span.filter(|_| model.today.is_none());
    let opened = open.and_then(|id| {
        let person = || {
            model
                .people
                .iter()
                .position(|p| p.page == id)
                .map(Open::Person)
        };
        model.block_of(id).map(Open::Scene).or_else(person)
    });
    let board = Board::new(model, kept.unwrap_or_default(), phone());
    board.open.set(opened);
    let choosing = RwSignal::new(false);
    let lanes_button = (!phone()).then(|| {
        view! { <Button variant=ButtonStyle::Tonal icon="person" on:click=move |_| choosing.set(true)>"Characters"</Button> }
    });
    view! {
        <div class="wa-vtl-bar">
            <ViewSwitch mode=Mode::Visual />
            <Segmented label="Colour blocks by" options=COLOURS.to_vec() selected=board.colour on_select=move |c| board.colour.set(c) />
            {lanes_button}
        </div>
        <div class="wa-graph__main wa-vtl-main" class:wa-graph__main--panel=move || board.open.get().is_some()>
            <Field board=board kept=kept.is_some() />
            {side(board)}
            {tray(board)}
        </div>
        {dialog(board, choosing)}
    }
}
