//! The table on wide windows: a sticky header that sorts, one row per page.
//!
//! A click on a row opens the page (one listener for every row); with "Edit cells" on,
//! sheet values edit in place and only the title opens the page.

use leptos::ev::MouseEvent;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, CustomAttribute, ElementChild, For, Get,
    GetUntracked, GlobalAttributes, IntoAny, IntoView, OnAttribute, With, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{Column, TableView};
use wa_domain::FieldDef;
use wasm_bindgen::JsCast;

use super::cell::EditCell;
use super::model::Line;
use super::{Table, prefs};
use crate::components::{EmptyState, Icon};
use crate::screens::page::page_id;
use crate::screens::search::kit::{facts_href, page_href};
use crate::state::use_app;

/// The table.
#[component]
pub fn Grid(
    /// The shared table.
    table: Table,
) -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let open = move |event: MouseEvent| {
        if let Some(id) = clicked_row(&event, table.editing.get_untracked()) {
            navigate(&page_href(id), NavigateOptions::default());
        }
    };
    let head = move || {
        let view = table.view(app);
        let fields = table.fields();
        let columns = core::iter::once(Column::Title).chain(prefs::shown(&view, &fields));
        columns
            .map(|column| header(table, &view, &fields, column))
            .collect_view()
    };
    let rows = move || {
        let editing = table.editing.get();
        let shown = prefs::shown(&table.view(app), &table.fields());
        let (lines, _) = table.lines.get();
        lines
            .into_iter()
            .map(|line| (line, editing, shown.clone()))
            .collect::<Vec<_>>()
    };
    let empty = move || table.lines.with(|(lines, _)| lines.is_empty());
    view! {
        <div class="wa-wtable__scroll">
            <table class="wa-wtable__grid">
                <thead><tr>{head}</tr></thead>
                <tbody on:click=open>
                    <For each=rows key=row_key let((line, editing, shown))>
                        <Row table=table line=line editing=editing shown=shown />
                    </For>
                </tbody>
            </table>
            {move || empty().then(|| view! {
                <EmptyState icon="search" title="No pages here" body="Nothing matches the search and chips. Clear them to see every page." />
            })}
        </div>
    }
}

/// Rows keep their nodes while cells are edited, so a save never takes the focus away.
fn row_key(item: &(Line, bool, Vec<Column>)) -> (wa_domain::PageId, Option<Line>, Vec<Column>) {
    let (line, editing, shown) = item;
    (line.id, (!editing).then(|| line.clone()), shown.clone())
}

/// The page of the row clicked, unless the click was on a link or a field being edited.
fn clicked_row(event: &MouseEvent, editing: bool) -> Option<wa_domain::PageId> {
    let target = event.target()?.dyn_into::<web_sys::Element>().ok()?;
    if editing
        || target
            .closest("a, input, select, button")
            .ok()
            .flatten()
            .is_some()
    {
        return None;
    }
    let row = target.closest("tr[data-page]").ok().flatten()?;
    page_id(&row.get_attribute("data-page")?)
}

fn header(
    table: Table,
    view: &TableView,
    fields: &[FieldDef],
    column: Column,
) -> impl IntoView + use<> {
    let app = use_app();
    let label = prefs::label(&column, fields);
    let sort = view.sort.as_ref().filter(|sort| sort.column == column);
    let by_title = view.sort.is_none() && column == Column::Title;
    let aria = match sort {
        Some(sort) if sort.descending => "descending",
        Some(_) => "ascending",
        None if by_title => "ascending",
        None => "none",
    };
    let arrow = (aria != "none").then(|| {
        let class = if aria == "descending" {
            "wa-wtable__arrow wa-wtable__arrow--down"
        } else {
            "wa-wtable__arrow"
        };
        view! { <Icon name="expand_more" class=class /> }
    });
    let class = match column {
        Column::Title => "wa-wtable__th wa-wtable__th--title",
        Column::Scenes => "wa-wtable__th wa-wtable__th--number",
        Column::Field(_) | Column::Tags | Column::Edited => "wa-wtable__th",
    };
    view! {
        <th class=class scope="col" aria-sort=aria>
            <button type="button" class="wa-wtable__sort" on:click=move |_| {
                let column = column.clone();
                table.edit_view(app, |kept| prefs::sort_by(kept, column));
            }>
                {label}
                {arrow}
            </button>
        </th>
    }
}

#[component]
fn Row(table: Table, line: Line, editing: bool, shown: Vec<Column>) -> impl IntoView {
    let id = line.id;
    let cells = shown
        .into_iter()
        .zip(line.cells)
        .map(|(column, words)| {
            let class = if column == Column::Scenes {
                "wa-wtable__td wa-wtable__td--number"
            } else {
                "wa-wtable__td"
            };
            let inner = match column {
                Column::Field(key) if line.changing.contains(&key) => {
                    let href = facts_href(id, &key);
                    view! { <a class="wa-wtable__path" href=href title="Changes in the story">{words}</a> }.into_any()
                },
                Column::Field(key) if editing => {
                    view! { <EditCell table=table id=id key=key words=words /> }.into_any()
                },
                Column::Title
                | Column::Field(_)
                | Column::Tags
                | Column::Scenes
                | Column::Edited => words.into_any(),
            };
            view! { <td class=class>{inner}</td> }
        })
        .collect_view();
    let class = if line.trashed {
        "wa-wtable__row wa-wtable__row--trashed"
    } else {
        "wa-wtable__row"
    };
    view! {
        <tr class=class data-page=id.to_string()>
            <th class="wa-wtable__td wa-wtable__td--title" scope="row">
                <a href=page_href(id)>{line.title}</a>
                {line.trashed.then(|| view! { <span class="wa-wtable__trash">"In trash"</span> })}
            </th>
            {cells}
        </tr>
    }
}
