//! One entry of the trash: what it was, where, the start of its text, Restore and Delete.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, component, view,
};
use wa_api::TrashEntry;

use super::actions::restore;
use super::ask::Asked;
use super::text::{also, meta, needed, place};
use crate::clock;
use crate::components::{Button, ButtonStyle, Icon, IconButton, ListItem};
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::kind_icon;
use crate::state::use_app;

/// A page in the trash. Its title and text open the reading screen.
#[component]
pub fn Row(
    /// The page.
    entry: TrashEntry,
    /// Set to ask before deleting it.
    asked: RwSignal<Option<Asked>>,
) -> impl IntoView {
    let app = use_app();
    let title = shown_title(&entry.title);
    let href = format!("{}/{}", super::HREF, entry.id);
    let excerpt = (!entry.excerpt.is_empty() && entry.excerpt != entry.title)
        .then(|| view! { <span class="wa-trash__excerpt">{entry.excerpt.clone()}</span> });
    let about = meta(&entry, clock::now());
    let icon = kind_icon(entry.kind.as_str());
    let (was, mark, more) = (place(&entry), badge(&entry), also(&entry));
    let held = needed(&entry);
    let (to_restore, to_delete) = (entry.clone(), Box::new(entry));
    view! {
        <li class="wa-trash__item">
            <a class="wa-trash__text" href=href>
                <span class="wa-trash__meta">
                    <Icon name=icon />
                    {about}
                </span>
                <span class="wa-trash__title">{title}{mark}</span>
                {excerpt}
                <span class="wa-trash__place">{was}</span>
                {more.map(|line| view! { <span class="wa-trash__place">{line}</span> })}
                {held.map(|line| view! { <span class="wa-trash__place">{line}</span> })}
            </a>
            <div class="wa-trash__actions">
                <Button variant=ButtonStyle::Tonal icon="restore_from_trash" on:click=move |_| restore(app, to_restore.clone(), || {})>
                    "Restore"
                </Button>
                {held.is_none().then(|| view! {
                    <IconButton icon="delete" label="Delete for good…" on:click=move |_| asked.set(Some(Asked::One(to_delete.clone()))) />
                })}
            </div>
        </li>
    }
}

/// Marks a conflict copy.
pub fn badge(entry: &TrashEntry) -> Option<impl IntoView + use<>> {
    entry
        .conflict
        .then(|| view! { <span class="wa-trash__badge">"Conflict copy"</span> })
}

/// The way in at the end of the binder and the wiki.
#[component]
pub fn TrashLink() -> impl IntoView {
    view! {
        <div class="wa-list wa-list--inset wa-trash-link">
            <ListItem headline="Trash" icon="delete" href=super::HREF />
        </div>
    }
}
