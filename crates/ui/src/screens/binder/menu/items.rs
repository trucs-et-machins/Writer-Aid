//! The items of a binder row's menu: new pages, moves, the status dots, the manuscript
//! export and the backup.

use std::rc::Rc;

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, GlobalAttributes, IntoView,
    LocalStorage, OnAttribute, RwSignal, Set, StoredValue, WithValue, component, use_context, view,
};
use wa_api::CreatePage;
use wa_domain::{KindKey, PageId, Status, builtin};

use super::super::actions::{self, Go};
use super::super::tree::{Row, Step, held, step};
use super::RowMenu;
use crate::components::{Icon, aria_bool, status_name};
use crate::platform;
use crate::screens::board::state::BoardState;
use crate::screens::page::scenes;
use crate::screens::page::text::{kind_name, status_class};
use crate::screens::settings::backup::Ask;
use crate::state::AppState;

/// "New scene below", and "New scene inside" a chapter.
pub fn creations(
    app: AppState,
    row: &Row,
    menu: RwSignal<Option<RowMenu>>,
    go: StoredValue<Go, LocalStorage>,
) -> impl IntoView + use<> {
    let kind = row.page.kind.clone();
    let mut items = vec![(
        format!("New {} below", kind_name(kind.as_str()).to_lowercase()),
        CreatePage {
            kind,
            title: String::new(),
            parent: row.parent,
            after: Some(row.page.id),
        },
    )];
    if let Some(inner) = held(row.page.kind.as_str()).and_then(|inner| KindKey::new(inner).ok()) {
        let label = format!("New {} inside", kind_name(inner.as_str()).to_lowercase());
        items.push((
            label,
            CreatePage {
                kind: inner,
                title: String::new(),
                parent: Some(row.page.id),
                after: None,
            },
        ));
    }
    items
        .into_iter()
        .map(|(label, call)| {
            let create = move |_| {
                menu.set(None);
                actions::create(app, call.clone(), go.with_value(Rc::clone));
            };
            view! {
                <button type="button" role="menuitem" class="wa-menu__item" on:click=create>
                    <Icon name="add" />
                    {label}
                </button>
            }
        })
        .collect_view()
}

/// The corkboard, when the menu is the board's own (`flat`) and the board is in scope.
/// A binder menu never takes it, even where the board sits beside the binder.
pub fn corkboard_for<T>(flat: bool, board: Option<T>) -> Option<T> {
    board.filter(|_| flat)
}

/// Up, down and, unless `flat`, indent and outdent, where there is room. On the corkboard a
/// move goes through the board's shift, which offers Undo.
pub fn moves(
    app: AppState,
    row: &Row,
    menu: RwSignal<Option<RowMenu>>,
    flat: bool,
) -> impl IntoView + use<> {
    let board = corkboard_for(flat, use_context::<BoardState>());
    let options = [
        (Step::Up, "Move up", "wa-binder-menu__up", "expand_more"),
        (Step::Down, "Move down", "", "expand_more"),
        (Step::Indent, "Indent", "", "chevron_right"),
        (
            Step::Outdent,
            "Outdent",
            "wa-binder-menu__back",
            "chevron_right",
        ),
    ];
    options
        .into_iter()
        .filter(|(way, ..)| !flat || matches!(way, Step::Up | Step::Down))
        .filter_map(|(way, label, turn, icon)| {
            let call = step(row, way)?;
            let shift = move |_| {
                menu.set(None);
                match board {
                    Some(board) => board.shift(call.clone(), true),
                    None => actions::shift(app, call.clone()),
                }
            };
            Some(view! {
                <button type="button" role="menuitem" class="wa-menu__item" on:click=shift>
                    <Icon name=icon class=turn />
                    {label}
                </button>
            })
        })
        .collect_view()
}

#[cfg(test)]
mod tests;

/// "Merge with next", for a scene or chapter with nothing under it that has one after it.
pub fn merge(app: AppState, row: &Row, menu: RwSignal<Option<RowMenu>>) -> impl IntoView + use<> {
    let kinds = [builtin::SCENE, builtin::CHAPTER];
    let fits = row.children == 0 && kinds.contains(&row.page.kind.as_str());
    let (id, next) = (row.page.id, row.next.filter(|_| fits));
    next.map(|next| {
        let pick = move |_| {
            menu.set(None);
            scenes::merge(app, id, next);
        };
        view! {
            <button type="button" role="menuitem" class="wa-menu__item" on:click=pick>
                <Icon name="add_link" />
                {format!("Merge with next {}", kind_name(row.page.kind.as_str()).to_lowercase())}
            </button>
        }
    })
}

/// "Export manuscript…" on a book, part or chapter: Markdown, or a standard `.docx`.
pub fn manuscript(
    row: &Row,
    menu: RwSignal<Option<RowMenu>>,
    export: RwSignal<Option<PageId>>,
) -> impl IntoView + use<> {
    let id = row.page.id;
    let shown = [builtin::BOOK, builtin::PART, builtin::CHAPTER].contains(&row.page.kind.as_str());
    let pick = move |_| {
        menu.set(None);
        export.set(Some(id));
    };
    shown.then(|| {
        view! {
            <button type="button" role="menuitem" class="wa-menu__item" on:click=pick>
                <Icon name="article" />
                "Export manuscript…"
            </button>
        }
    })
}

/// "Export as plain text…" and "Import a backup here…", where folders can be chosen.
pub fn backups(
    row: &Row,
    menu: RwSignal<Option<RowMenu>>,
    backup: RwSignal<Option<Ask>>,
) -> impl IntoView + use<> {
    let id = row.page.id;
    let items = [
        ("ios_share", "Export as plain text…", Ask::Export(Some(id))),
        ("folder", "Import a backup here…", Ask::Import(Some(id))),
    ];
    let buttons = items.map(|(icon, label, ask)| {
        let pick = move |_| {
            menu.set(None);
            backup.set(Some(ask));
        };
        view! {
            <button type="button" role="menuitem" class="wa-menu__item" on:click=pick>
                <Icon name=icon />
                {label}
            </button>
        }
    });
    (!platform::is_android()).then(|| {
        view! {
            <hr class="wa-menu__divider" />
            {buttons.into_iter().collect_view()}
        }
    })
}

/// The four statuses as dots; the current one is pressed.
#[component]
pub fn StatusPick(
    /// The app state.
    app: AppState,
    /// The page whose status changes.
    id: PageId,
    /// Its status now.
    current: Option<Status>,
    /// The menu, closed after a pick.
    menu: RwSignal<Option<RowMenu>>,
) -> impl IntoView {
    let dots = [Status::Idea, Status::Draft, Status::Revised, Status::Final]
        .into_iter()
        .map(|status| {
            let pick = move |_| {
                menu.set(None);
                actions::set_status(app, id, status);
            };
            view! {
                <button
                    type="button"
                    role="menuitemradio"
                    class="wa-binder-menu__status"
                    aria-checked=aria_bool(current == Some(status))
                    aria-label=status_name(status)
                    title=status_name(status)
                    on:click=pick
                >
                    <span class=status_class(Some(status))></span>
                    <span class="wa-binder-menu__letter">{status_name(status).get(..1).unwrap_or_default().to_owned()}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="wa-binder-menu__statuses" role="group" aria-label="Status">{dots}</div>
    }
}
