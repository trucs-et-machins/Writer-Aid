//! One field on the sheet: its input, the menu that leads to its history, and a line per
//! change ("↳ grey, from 14 Thaw 312"). A field that never changes shows no line.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, IntoView, Memo, OnAttribute, With,
    component, view,
};
use wa_domain::{FieldDef, in_order};

use super::changes::line;
use super::history::History;
use super::place::{Place, ValueInput};
use crate::components::{Icon, Menu, MenuItem};
use crate::state::use_app;

/// The field `def` of the sheet on screen.
#[component]
pub fn FactField(
    /// The field.
    def: FieldDef,
    /// The dialog showing how it changes.
    history: History,
) -> impl IntoView {
    let app = use_app();
    let place = Place::of(app, history.state, def.key.clone());
    let label = format!("More about {}", def.label);
    let asked = def.clone();
    view! {
        <div class="wa-fact">
            <ValueInput place=place ty=def.ty.clone() label=def.label.clone() help=def.help.clone() />
            <div class="wa-fact__menu">
                <Menu label=label>
                    {
                        let field = asked.clone();
                        view! { <MenuItem icon="history" label="Changes in the story…" on:click=move |_| history.show(app, field.clone()) /> }
                    }
                </Menu>
            </div>
            <Lines def=def history=history />
        </div>
    }
}

/// A line per change; each opens the history.
#[component]
fn Lines(def: FieldDef, history: History) -> impl IntoView {
    let app = use_app();
    let key = def.key.clone();
    let lines = Memo::new(move |_| {
        let changes = history
            .state
            .meta
            .with(|meta| meta.field_changes.get(&key).cloned())
            .unwrap_or_default();
        app.titles.with(|titles| {
            history.calendar.with(|calendar| {
                let words = |change| line(change, calendar, titles);
                in_order(&changes)
                    .into_iter()
                    .map(words)
                    .collect::<Vec<_>>()
            })
        })
    });
    move || {
        let rows = lines.get().into_iter().map(|line| {
            let def = def.clone();
            view! {
                <li>
                    <button type="button" class="wa-fact__line" on:click=move |_| history.show(app, def.clone())>
                        <span aria-hidden="true">"↳"</span>
                        <span class="wa-fact__words">{line}</span>
                        <Icon name="chevron_right" />
                    </button>
                </li>
            }
        });
        let rows: Vec<_> = rows.collect();
        (!rows.is_empty()).then(|| view! { <ul class="wa-fact__lines">{rows.collect_view()}</ul> })
    }
}
