//! The wiki as a table (`/wiki/table?kind=`), with filter chips above it.
//!
//! One kind's pages as rows, one column per sheet field plus tags, scenes and last change;
//! a compact list on phones. Columns, their order and the sort are kept per device and per
//! kind (`Settings.tables`).

pub mod bar;
pub mod cell;
pub mod columns;
pub mod compact;
pub mod filter;
pub mod grid;
pub mod model;
pub mod prefs;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, Memo,
    OnAttribute, RwSignal, Set, Update, With, component, view,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_location;
use wa_api::{ApiError, KindTable, TableView, WikiTable};
use wa_domain::{FieldDef, KindKey, builtin};

use self::bar::{FilterBar, KindChips};
use self::columns::ColumnsButton;
use self::compact::CompactList;
use self::filter::{Filters, found, kept};
use self::grid::Grid;
use self::model::{Context, Line};
use super::SearchBox;
use super::state::query;
use crate::clock;
use crate::components::{Icon, TopBar};
use crate::screens::page::changes;
use crate::screens::search::kit::param;
use crate::state::{AppState, WindowClass, use_app};

/// The address of the table.
pub const HREF: &str = "/wiki/table";

/// The table of `kind`.
pub fn href(kind: &KindKey) -> String {
    format!("{HREF}?kind={kind}")
}

/// What the table's parts share.
#[derive(Clone, Copy, Debug)]
pub struct Table {
    /// The kind shown.
    pub kind: RwSignal<Option<KindKey>>,
    /// Its rows and fields, once loaded.
    pub data: RwSignal<Option<KindTable>>,
    /// The chips that are on.
    pub filters: RwSignal<Filters>,
    /// Cells can be edited (wide windows).
    pub editing: RwSignal<bool>,
    /// The rows on screen, sorted, and how many the search leaves.
    pub lines: Memo<(Vec<Line>, usize)>,
}

impl Table {
    /// The template's fields (tracked).
    pub fn fields(self) -> Vec<FieldDef> {
        self.data
            .with(|data| data.as_ref().map(|data| data.fields.clone()))
            .unwrap_or_default()
    }

    /// This kind's columns and sort on this device (tracked).
    pub fn view(self, app: AppState) -> TableView {
        let Some(kind) = self.kind.get() else {
            return TableView::default();
        };
        app.settings
            .with(|settings| settings.tables.get(&kind).cloned())
            .unwrap_or_default()
    }

    /// Changes this kind's columns or sort and keeps them; the default is not stored.
    pub fn edit_view(self, app: AppState, edit: impl FnOnce(&mut TableView)) {
        let Some(kind) = self.kind.get_untracked() else {
            return;
        };
        app.edit_settings(|settings| {
            let mut view = settings.tables.remove(&kind).unwrap_or_default();
            edit(&mut view);
            if view != TableView::default() {
                settings.tables.insert(kind, view);
            }
        });
    }
}

/// The kind asked for in the address (characters by default), and whether `?edit` asks
/// for "Edit cells" at once.
fn asked() -> (Option<KindKey>, bool) {
    let search = use_location().search.get_untracked();
    let kind = param(&search, "kind")
        .and_then(|kind| KindKey::new(&kind).ok())
        .or_else(|| KindKey::new(builtin::CHARACTER).ok());
    (kind, param(&search, "edit").is_some())
}

/// Loads the table of the kind shown, again when pages change.
fn load(app: AppState, table: Table) {
    Effect::new(move |_| {
        changes::track();
        let Some(kind) = table.kind.get() else {
            return;
        };
        spawn_local(async move {
            match app.call(&WikiTable { kind: kind.clone() }).await {
                Ok(found) if table.kind.get_untracked() == Some(kind) => {
                    table.data.set(Some(found));
                },
                Ok(_) | Err(ApiError::Locked) => {},
                Err(error) => app.toasts.error(&error),
            }
        });
    });
}

fn lines_memo(app: AppState, table: Table) -> Memo<(Vec<Line>, usize)> {
    Memo::new(move |_| {
        let needle = query();
        let view = table.view(app);
        let filters = table.filters.get();
        table.data.with(|data| {
            let Some(data) = data else {
                return (Vec::new(), 0);
            };
            let searched = found(&data.rows, &needle);
            let rows = kept(&searched, &filters);
            let shown = prefs::shown(&view, &data.fields);
            app.titles.with(|titles| {
                let cx = Context {
                    titles,
                    now: clock::now(),
                };
                let lines = model::lines(&rows, &shown, view.sort.as_ref(), &cx);
                (lines, searched.len())
            })
        })
    })
}

/// The screen.
#[component]
pub fn WikiTableScreen() -> impl IntoView {
    let app = use_app();
    let (start, edit) = asked();
    let kind = RwSignal::new(start);
    let data = RwSignal::new(None::<KindTable>);
    let filters = RwSignal::new(Filters::default());
    let editing = RwSignal::new(edit);
    let mut table = Table {
        kind,
        data,
        filters,
        editing,
        lines: Memo::new(|_| (Vec::new(), 0)),
    };
    table.lines = lines_memo(app, table);
    load(app, table);
    Effect::new(move |_| {
        if kind.get().is_some() {
            filters.update(|filters| *filters = Filters::default());
        }
    });
    let compact = move || app.window.get() == WindowClass::Compact;
    let body = move || match (table.data.with(Option::is_some), compact()) {
        (false, _) => EitherOf3::A(view! { <p class="wa-wtable__note">"Opening the table…"</p> }),
        (true, true) => EitherOf3::B(view! { <CompactList table=table /> }),
        (true, false) => EitherOf3::C(view! { <Grid table=table /> }),
    };
    view! {
        <TopBar title="Table" overline="Wiki" back="/wiki">
            <EditToggle table=table />
            <ColumnsButton table=table />
            <a class="wa-btn wa-btn--text wa-wtable__cards" href="/wiki"><Icon name="dashboard_customize" />"Cards"</a>
        </TopBar>
        <div class="wa-pane__body wa-wtable">
            <div class="wa-wtable__top">
                <KindChips table=table />
                <div class="wa-wtable__search"><SearchBox /></div>
                <FilterBar table=table />
            </div>
            {body}
        </div>
    }
}

/// "Edit cells": on wide windows, sheet values turn into fields saved like the sheet's.
#[component]
fn EditToggle(table: Table) -> impl IntoView {
    let app = use_app();
    let wide = move || app.window.get() != WindowClass::Compact;
    move || {
        wide().then(|| {
            let on = move || table.editing.get();
            view! {
                <button
                    type="button"
                    class="wa-btn wa-btn--text"
                    aria-pressed=move || if on() { "true" } else { "false" }
                    on:click=move |_| table.editing.update(|editing| *editing = !*editing)
                >
                    {move || view! { <Icon name=if on() { "check" } else { "edit" } /> }}
                    {move || if on() { "Done" } else { "Edit cells" }}
                </button>
            }
        })
    }
}
