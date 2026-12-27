//! One card: status and words, title (opens the page), synopsis (a tap edits it), a handle
//! to move it and its menu. While edited, title and synopsis are fields saved as typed.

pub mod fields;

use leptos::ev::{KeyboardEvent, MouseEvent};
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CustomAttribute, ElementChild, Get, GlobalAttributes, IntoAny,
    IntoView, Memo, OnAttribute, Set, StyleAttribute, With, WithUntracked, component, view,
};
use wa_domain::PageId;
use wasm_bindgen::JsCast as _;
use web_sys::Element;

use self::fields::Fields;
use super::state::BoardState;
use super::{drag, model};
use crate::components::{Icon, StatusDot, status_name};
use crate::screens::binder::menu::RowMenu;
use crate::screens::binder::tree::Row;
use crate::screens::page::text::{count, shown_title};

/// A card of the board.
#[component]
pub fn Card(
    /// The board.
    board: BoardState,
    /// The page.
    id: PageId,
) -> impl IntoView {
    let row = Memo::new(move |_| {
        board
            .sections
            .with(|all| model::find(all, id).map(|(row, _)| row.clone()))
    });
    let editing = Memo::new(move |_| board.editing.get() == Some(id));
    let aimed = move || {
        let spot = board.dragging.spot();
        spot.is_some()
            && spot
                == board
                    .sections
                    .with(|all| model::find(all, id).map(|it| it.1))
    };
    let inside = move || {
        if editing.get() {
            return view! { <Fields board=board id=id row=row /> }.into_any();
        }
        row.get()
            .map(|row| view! { <Face board=board row=row /> })
            .into_any()
    };
    view! {
        <article
            class="wa-card wa-card--outlined wa-board-card"
            class:wa-board-card--lifted=move || board.dragging.lifts(id)
            class:wa-board-card--before=aimed
            class:wa-board-card--open=move || editing.get()
            data-card=id.to_string()
            style=move || board.dragging.style(id)
            on:pointerdown=move |event| drag::down(&event, board, id)
            on:keydown=move |event| keys(&event, board, id)
        >
            {inside}
        </article>
    }
}

/// Alt and an arrow key move the card one place; on the handle the arrows alone do.
fn keys(event: &KeyboardEvent, board: BoardState, id: PageId) {
    let on = match event.key().as_str() {
        "ArrowRight" | "ArrowDown" => true,
        "ArrowLeft" | "ArrowUp" => false,
        _ => return,
    };
    let target = event.target().and_then(|it| it.dyn_into::<Element>().ok());
    let within = |selector: &str| {
        let found = target.as_ref().map(|it| it.closest(selector));
        found.is_some_and(|found| found.ok().flatten().is_some())
    };
    let other = event.ctrl_key() || event.meta_key() || event.shift_key();
    let wanted = event.alt_key() || within(".wa-board-card__handle");
    if other || !wanted || within("input, textarea") {
        return;
    }
    event.prevent_default();
    let call = board
        .sections
        .with_untracked(|all| model::step(all, id, on));
    if let Some(call) = call {
        board.shift(call, true);
    }
}

/// The card as it is read.
#[component]
fn Face(board: BoardState, row: Row) -> impl IntoView {
    let id = row.page.id;
    let title = shown_title(&row.page.title);
    let status = row.page.status.map(|status| {
        view! { <span class="wa-status-tag"><StatusDot status=status />{status_name(status)}</span> }
    });
    let total = if row.total == 0 {
        "No words yet".to_owned()
    } else {
        count(row.total)
    };
    let synopsis = row.page.synopsis.trim().to_owned();
    let blank = synopsis.is_empty();
    let shown = if blank {
        "Add a synopsis…".to_owned()
    } else {
        synopsis
    };
    let edit_label = format!("Edit the title and synopsis of “{title}”");
    let menu_label = format!("Actions for “{title}”");
    let handle_label = format!("Move “{title}” with the arrow keys, or drag it");
    let open = move |event: MouseEvent| {
        let button = event
            .current_target()
            .and_then(|it| it.dyn_into::<Element>().ok());
        let rect = button.map(|button| button.get_bounding_client_rect());
        let menu = RowMenu::at(row.clone(), rect.as_ref());
        board.menu.set(Some(RowMenu { flat: true, ..menu }));
    };
    view! {
        <span class="wa-board-card__meta">
            {status}
            <span class="wa-board-card__words">{total}</span>
            <button type="button" class="wa-icon-btn wa-board-card__handle" aria-label=handle_label title="Move">
                <Icon name="open_with" />
            </button>
            <button type="button" class="wa-icon-btn wa-board-card__more" aria-label=menu_label title="Page actions" aria-haspopup="menu" on:click=open>
                <Icon name="more_vert" />
            </button>
        </span>
        <a class="wa-board-card__title" href=format!("/page/{id}") draggable="false">{title}</a>
        <button
            type="button"
            class="wa-board-card__synopsis"
            class:wa-board-card__synopsis--blank=blank
            aria-description=edit_label
            on:click=move |_| board.editing.set(Some(id))
        >
            <span>{shown}</span>
        </button>
    }
}
