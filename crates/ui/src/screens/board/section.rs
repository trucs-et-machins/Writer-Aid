//! One part or chapter of the board: its heading, its cards, and the button that adds one.

use leptos::prelude::{
    ClassAttribute, CustomAttribute, ElementChild, For, Get, IntoView, Memo, OnAttribute, Show,
    With, WithUntracked, component, view,
};
use wa_domain::{KindKey, PageId};

use super::card::Card;
use super::model::Section;
use super::state::BoardState;
use crate::components::Icon;
use crate::screens::binder::tree::Row;
use crate::screens::page::text::{kind_name, shown_title, words};

/// A heading, its cards, and the button that adds one.
#[component]
pub fn SectionView(
    /// The board.
    board: BoardState,
    /// The section, by its key: its place on the board may change.
    key: String,
) -> impl IntoView {
    let at = Memo::new(move |_| {
        board
            .sections
            .with(|all| all.iter().position(|it| it.key == key))
    });
    let section = Memo::new(move |_| {
        let at = at.get()?;
        board.sections.with(|all| all.get(at).cloned())
    });
    let heading = Memo::new(move |_| section.with(|it| it.as_ref()?.heading.clone()));
    let ids = move || {
        section.with(|it| {
            let cards = it.as_ref().map(|it| it.cards.iter().map(|row| row.page.id));
            cards.map_or_else(Vec::new, Iterator::collect::<Vec<PageId>>)
        })
    };
    let count = Memo::new(move |_| section.with(|it| it.as_ref().map_or(0, |it| it.cards.len())));
    let aimed = move || {
        board
            .dragging
            .spot()
            .filter(|spot| Some(spot.section) == at.get())
    };
    let last = move || aimed().is_some_and(|spot| spot.index >= count.get());
    let kind = Memo::new(move |_| section.with(|it| it.as_ref().and_then(Section::new_kind)));
    let add = move |_| {
        if let Some(call) = section.with_untracked(|it| it.as_ref().and_then(Section::add)) {
            board.add(call);
        }
    };
    view! {
        <section class="wa-board__section" data-section=move || at.get().map(|at| at.to_string())>
            {move || heading.with(|row| row.as_ref().map(heading_view))}
            <Show when=move || kind.with(Option::is_some)>
                <div class="wa-board__cards" class:wa-board__cards--last=last>
                    <For each=ids key=|id| *id children=move |id| view! { <Card board=board id=id /> } />
                    <button type="button" class="wa-board__add" on:click=add>
                        <Icon name="add" />
                        {move || kind.with(|kind| add_label(kind.as_ref()))}
                    </button>
                </div>
            </Show>
        </section>
    }
}

fn add_label(kind: Option<&KindKey>) -> String {
    let name = kind.map_or_else(|| "page".to_owned(), |kind| kind_name(kind.as_str()));
    format!("New {}", name.to_lowercase())
}

fn heading_view(row: &Row) -> impl IntoView + use<> {
    let class = if row.depth == 0 {
        "wa-board__heading wa-board__heading--top"
    } else {
        "wa-board__heading"
    };
    let synopsis = Some(row.page.synopsis.clone()).filter(|text| !text.trim().is_empty());
    let total = (row.total > 0).then(|| words(row.total));
    view! {
        <header class=class>
            <h2 class="wa-board__title">
                <a href=format!("/page/{}", row.page.id)>{shown_title(&row.page.title)}</a>
            </h2>
            <span class="wa-board__count">{total}</span>
            {synopsis.map(|text| view! { <p class="wa-board__synopsis">{text}</p> })}
        </header>
    }
}
