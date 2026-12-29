//! The corkboard (`/board`, and beside the binder on wide windows): the manuscript as cards
//! with status, title and synopsis under their chapters.
//!
//! Title and synopsis are typed on the card (`draft`). Cards move by dragging (`drag`), with
//! Alt and the arrow keys, or from their menu; `model` says where they may go. A move is a
//! `page.move` with an Undo.

pub mod card;
pub mod draft;
pub mod drag;
pub mod model;
pub mod section;
pub mod state;

use std::rc::Rc;

use leptos::ev::{self, KeyboardEvent};
use leptos::prelude::{
    ClassAttribute, ElementChild, For, Get, GetUntracked, GlobalAttributes, IntoAny, IntoView,
    NodeRefAttribute, OnAttribute, Set, SetValue, Show, With, component, on_cleanup,
    provide_context, view, window_event_listener,
};
use wa_domain::PageId;

use self::model::Section;
use self::section::SectionView;
use self::state::BoardState;
use crate::components::{EmptyState, TopBar};
use crate::layout::{Place, use_shell};
use crate::screens::binder::menu::RowActions;
use crate::screens::page::page_id;
use crate::screens::page::text::shown_title;
use crate::state::{AppState, use_app};

/// The corkboard screen.
#[component]
pub fn Corkboard() -> impl IntoView {
    let app = use_app();
    let board = BoardState::new(app);
    provide_context(board);
    save_first(app);
    if cfg!(feature = "demo") {
        board.editing.set(demo_card());
    }
    escape_drops(board);
    let empty = move || {
        let loaded = board.outline.with(Option::is_some);
        loaded && board.sections.with(Vec::is_empty)
    };
    let keys = move || {
        let of = |all: &Vec<Section>| all.iter().map(|it| it.key.clone()).collect::<Vec<_>>();
        board.sections.with(of)
    };
    let lifted = move || {
        board
            .dragging
            .drag
            .with(|drag| drag.is_some_and(|it| it.active))
    };
    view! {
        <BoardBar board=board />
        <div
            class="wa-pane__body wa-board"
            class:wa-board--dragging=lifted
            node_ref=board.body
            on:pointermove=move |event| drag::moved(&event, board)
            on:pointerup=move |_| drag::up(board)
            on:pointercancel=move |_| { board.dragging.cancel(); }
        >
            <Show when=empty>
                <EmptyState icon="sticky_note_2" title="Nothing on the board yet" body="Chapters and scenes appear here as cards.">
                    <a class="wa-btn wa-btn--tonal" href="/binder">"Open the binder"</a>
                </EmptyState>
            </Show>
            <For
                each=keys
                key=Clone::clone
                children=move |key| view! { <SectionView board=board key=key /> }
            />
        </div>
        <p class="wa-sr-only" role="status">{move || board.said.get()}</p>
        <RowActions menu=board.menu outline=board.outline />
    }
}

/// The demo's `?edit=demo:<key>`: opens that card, for screenshots.
fn demo_card() -> Option<PageId> {
    let search = crate::start::search();
    let (_, raw) = crate::start::pairs(&search).find(|(key, _)| *key == "edit")?;
    page_id(raw)
}

/// The book's title, with a way back to the binder where the board is a screen of its own.
#[component]
fn BoardBar(board: BoardState) -> impl IntoView {
    let title = move || {
        let book = board.outline.with(|it| it.as_ref()?.book.clone());
        book.map_or_else(|| "Manuscript".to_owned(), |book| shown_title(&book.title))
    };
    if use_shell().place.get_untracked() == Place::Board {
        view! { <TopBar title=title overline="Corkboard" back="/binder" /> }.into_any()
    } else {
        view! { <TopBar title=title overline="Corkboard" /> }.into_any()
    }
}

/// Escape puts a dragged card back.
fn escape_drops(board: BoardState) {
    let escape = window_event_listener(ev::keydown, move |event: KeyboardEvent| {
        if event.key() == "Escape" && board.dragging.cancel() {
            event.prevent_default();
        }
    });
    on_cleanup(move || {
        escape.remove();
        board.dragging.cancel();
    });
}

/// Saves the open card before the vault locks, and before a split or merge.
fn save_first(app: AppState) {
    app.before_lock
        .set_value(Some(Rc::new(move || draft::flush(app))));
    on_cleanup(move || app.before_lock.set_value(None));
}
