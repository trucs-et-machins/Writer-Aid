//! "Columns": show, hide and reorder the table's columns. On phones the first two shown
//! ones are the lines under each title.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView,
    OnAttribute, RwSignal, Set, component, view,
};
use wa_api::{Column, TableView};

use super::{Table, prefs};
use crate::components::{Button, ButtonStyle, Dialog, Icon, Switch};
use crate::state::{WindowClass, use_app};

/// The top-bar button and its dialog.
#[component]
pub fn ColumnsButton(
    /// The shared table.
    table: Table,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let hint = move || {
        if app.window.get() == WindowClass::Compact {
            "The first two shown columns appear under each title."
        } else {
            "Click a heading to sort by it; again to turn the order round."
        }
    };
    let rows = move || {
        let view = table.view(app);
        let fields = table.fields();
        let order = prefs::ordered(&view, &fields);
        let count = order.len();
        order
            .into_iter()
            .enumerate()
            .map(|(at, column)| {
                let place = Place {
                    shown: !view.hidden.contains(&column),
                    label: prefs::label(&column, &fields),
                    at,
                    count,
                };
                row(table, column, place)
            })
            .collect_view()
    };
    view! {
        <button type="button" class="wa-btn wa-btn--text" on:click=move |_| open.set(true)>
            <Icon name="visibility" />"Columns"
        </button>
        <Dialog open=open headline="Columns" icon="visibility">
            <p class="wa-wtable__hint">{hint}</p>
            <ul class="wa-wtable__columns">{rows}</ul>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| table.edit_view(app, |kept| *kept = TableView::default())>"Reset"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Done"</Button>
            </div>
        </Dialog>
    }
}

/// A column's line in the dialog.
struct Place {
    shown: bool,
    label: String,
    at: usize,
    count: usize,
}

fn row(table: Table, column: Column, place: Place) -> impl IntoView {
    let app = use_app();
    let (up, down, flip) = (column.clone(), column.clone(), column);
    let shift = move |moved: &Column, earlier: bool| {
        let fields = table.fields();
        table.edit_view(app, |kept| prefs::shift(kept, &fields, moved, earlier));
    };
    let Place {
        shown,
        label,
        at,
        count,
    } = place;
    let (first, last) = (at == 0, at + 1 >= count);
    view! {
        <li class="wa-wtable__column">
            <label class="wa-wtable__column-name">
                <Switch
                    checked=shown
                    on_toggle=move |_| table.edit_view(app, |kept| prefs::toggle(kept, &flip))
                />
                {label.clone()}
            </label>
            <button type="button" class="wa-icon-btn wa-wtable__up" aria-label=format!("Move {label} earlier") disabled=first
                on:click=move |_| shift(&up, true)>
                <Icon name="expand_more" />
            </button>
            <button type="button" class="wa-icon-btn" aria-label=format!("Move {label} later") disabled=last
                on:click=move |_| shift(&down, false)>
                <Icon name="expand_more" />
            </button>
        </li>
    }
}
