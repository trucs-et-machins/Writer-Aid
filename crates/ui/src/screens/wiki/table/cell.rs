//! A sheet value edited in its cell ("Edit cells"), saved like the sheet.
//!
//! Text, number or choice go out with `page.save_details`, over the row as last loaded or
//! saved. Link fields stay as words: they are picked on the page.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, GlobalAttributes, IntoAny, IntoView,
    OnAttribute, PropAttribute, Update, WithUntracked, component, event_target_value, view,
};
use leptos::task::spawn_local;
use wa_api::SaveMeta;
use wa_domain::{FieldKey, FieldType, FieldValue, PageId};

use super::Table;
use crate::screens::page::changes;
use crate::screens::page::sheet::field::{number_value, put, text_value};
use crate::state::{AppState, use_app};

/// Where a cell saves.
#[derive(Clone, Debug)]
struct Spot {
    table: Table,
    id: PageId,
    key: FieldKey,
    label: String,
}

/// One editable cell.
#[component]
pub fn EditCell(
    /// The shared table.
    table: Table,
    /// The row's page.
    id: PageId,
    /// The field.
    key: FieldKey,
    /// What the cell shows when it cannot be edited.
    words: String,
) -> impl IntoView {
    let found = table.data.with_untracked(|data| {
        let data = data.as_ref()?;
        let def = data.fields.iter().find(|def| def.key == key)?.clone();
        let row = data.rows.iter().find(|row| row.id == id)?;
        Some((def, row.meta.fields.get(&key).cloned()))
    });
    let Some((def, stored)) = found else {
        return words.into_any();
    };
    let spot = Spot {
        table,
        id,
        key,
        label: def.label,
    };
    match (def.ty, stored) {
        (FieldType::Text, Some(FieldValue::Text(text))) => text_input(spot, text).into_any(),
        (FieldType::Text, _) => text_input(spot, String::new()).into_any(),
        (FieldType::Number, Some(FieldValue::Number(number))) => {
            number_input(spot, number.to_string()).into_any()
        },
        (FieldType::Number, _) => number_input(spot, String::new()).into_any(),
        (FieldType::Choice { options }, Some(FieldValue::Choice(choice))) => {
            choice_select(spot, options, &choice).into_any()
        },
        (FieldType::Choice { options }, _) => choice_select(spot, options, "").into_any(),
        (FieldType::Link { kind } | FieldType::Links { kind }, _) => {
            drop(kind);
            words.into_any()
        },
    }
}

fn text_input(spot: Spot, text: String) -> impl IntoView {
    let app = use_app();
    let label = spot.label.clone();
    view! {
        <input class="wa-wtable__input" type="text" aria-label=label prop:value=text
            on:change=move |event| save(app, &spot, text_value(&event_target_value(&event))) />
    }
}

fn number_input(spot: Spot, digits: String) -> impl IntoView {
    let app = use_app();
    let label = spot.label.clone();
    view! {
        <input class="wa-wtable__input wa-wtable__input--number" type="text" inputmode="numeric"
            aria-label=label prop:value=digits
            on:change=move |event| match number_value(&event_target_value(&event)) {
                Ok(number) => save(app, &spot, number),
                Err(_) => app.toasts.show("Type a whole number, such as 42."),
            } />
    }
}

fn choice_select(spot: Spot, options: Vec<String>, current: &str) -> impl IntoView {
    let app = use_app();
    let label = spot.label.clone();
    let blank = current.is_empty();
    let items = options
        .into_iter()
        .map(|option| {
            let chosen = option == current;
            let shown = option.clone();
            view! { <option value=option selected=chosen>{shown}</option> }
        })
        .collect_view();
    view! {
        <select class="wa-wtable__input" aria-label=label
            on:change=move |event| {
                let picked = event_target_value(&event);
                save(app, &spot, (!picked.is_empty()).then_some(FieldValue::Choice(picked)));
            }>
            <option value="" selected=blank>"—"</option>
            {items}
        </select>
    }
}

/// Saves one value over the row as last known; the row takes the saved form.
fn save(app: AppState, spot: &Spot, value: Option<FieldValue>) {
    let (table, id) = (spot.table, spot.id);
    let Some(base) = table.data.with_untracked(|data| {
        let row = data.as_ref()?.rows.iter().find(|row| row.id == id)?;
        Some(row.meta.clone())
    }) else {
        return;
    };
    let mut meta = base.clone();
    put(&mut meta, spot.key.clone(), value);
    if meta == base {
        return;
    }
    spawn_local(async move {
        let call = SaveMeta {
            id,
            meta: meta.clone(),
            base,
        };
        match app.call(&call).await {
            Ok(saved) => {
                table.data.update(|data| {
                    let rows = data.as_mut().map(|data| data.rows.iter_mut());
                    if let Some(row) = rows.and_then(|mut rows| rows.find(|row| row.id == id)) {
                        row.meta = meta;
                        row.updated = saved.updated;
                    }
                });
                changes::bump();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
