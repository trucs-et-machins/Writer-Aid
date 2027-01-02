//! The phone's folders: where we are, what it holds, "Use this folder" and the folders in it.

use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, Get, GetValue,
    GlobalAttributes, IntoAny, IntoView, NodeRef, NodeRefAttribute, OnAttribute, Set, SetValue,
    Show, UpdateValue, component, request_animation_frame, view,
};
use wa_api::{FolderEntry, FolderView, SessionState};

use super::super::attempt::AttemptError;
use super::super::choose::{BackToList, Entry};
use super::form::Form;
use super::heading;
use super::new_folder::NewFolder;
use super::words::{SYNCED_MEANS, about, signs};
use crate::components::{Button, ButtonStyle, Icon};
use crate::platform::focus;
use crate::state::use_app;

/// The browser, with its loading and errors.
#[component]
pub fn Browse(
    /// The form.
    form: Form,
    /// How the writer came here.
    way: Entry,
    /// Whether the heading and later folders take the focus.
    focuses: bool,
) -> impl IntoView {
    form.shown.set_value(0);
    let busy = form.looking.busy;
    view! {
        {heading("Choose a folder", focuses)}
        {move || form.view.get().map(|view| view! { <Place form=form view=view focuses=focuses /> })}
        <p class="wa-connect__text" role="status">
            {move || busy.get().then_some("Looking at the folders…")}
        </p>
        <AttemptError attempt=form.looking />
        <Show when=move || form.looking.error.get().is_some()>
            <div class="wa-connect__actions">
                <Button variant=ButtonStyle::Tonal on:click=move |_| form.retry()>"Try again"</Button>
            </div>
        </Show>
        {way.has_back().then(|| view! { <div class="wa-connect__actions"><BackToList /></div> })}
    }
}

/// One folder: the steps above it, what it is, what can be done, and the folders in it.
#[component]
fn Place(form: Form, view: FolderView, focuses: bool) -> impl IntoView {
    let app = use_app();
    let joining = app.session_state() == Some(SessionState::NoVault);
    let said = about(&view, joining);
    let here = view.here.path.clone();
    let use_it = said.use_it.then(|| here.clone()).flatten();
    let make_in = here.filter(|_| !joining);
    view! {
        <Crumbs form=form view=view.clone() focuses=focuses />
        <div class="wa-phone-folder__about" role="status">
            {said.lines.into_iter().map(|line| view! { <p>{line}</p> }).collect_view()}
            {use_it.is_some().then(|| view! { <p>{SYNCED_MEANS}</p> })}
        </div>
        <AttemptError attempt=form.connecting().attempt />
        <Actions form=form use_it=use_it here=make_in />
        <Folders form=form folders=view.folders />
    }
}

/// The steps above, which go there when tapped, and where we are.
#[component]
fn Crumbs(form: Form, view: FolderView, focuses: bool) -> impl IntoView {
    let node = NodeRef::<html::Li>::new();
    form.shown
        .update_value(|shown| *shown = shown.saturating_add(1));
    let moved = focuses && form.shown.get_value() > 1;
    Effect::new(move |_| {
        if moved && let Some(here) = node.get() {
            request_animation_frame(move || focus::go_to(&here));
        }
    });
    let deep = !view.above.is_empty();
    let above = view.above.into_iter().enumerate().map(|(depth, step)| {
        let path = step.path.clone();
        view! {
            <li>
                {(depth > 0).then(|| view! { <Icon name="chevron_right" /> })}
                <button type="button" class="wa-crumbs__step" on:click=move |_| form.go(path.clone())>
                    {step.name}
                </button>
            </li>
        }
    });
    view! {
        <nav aria-label="Where you are">
            <ol class="wa-crumbs">
                {above.collect_view()}
                <li class="wa-crumbs__here" aria-current="location" tabindex="-1" node_ref=node>
                    {deep.then(|| view! { <Icon name="chevron_right" /> })}
                    <span>{view.here.name}</span>
                </li>
            </ol>
        </nav>
    }
}

/// "Use this folder" and "New folder…" (`here`: where one can be made), or its name.
#[component]
fn Actions(form: Form, use_it: Option<String>, here: Option<String>) -> impl IntoView {
    move || {
        match (form.naming.get(), here.clone()) {
        (true, Some(inside)) => view! { <NewFolder form=form inside=inside /> }.into_any(),
        (_, here) => view! {
            <div class="wa-connect__actions wa-phone-folder__actions">
                {use_it.clone().map(|path| view! { <UseIt form=form path=path /> })}
                {here.map(|_path| view! {
                    <Button variant=ButtonStyle::Outlined icon="add" on:click=move |_| form.naming.set(true)>
                        "New folder…"
                    </Button>
                })}
            </div>
        }
        .into_any(),
    }
    }
}

/// "Use this folder".
#[component]
fn UseIt(form: Form, path: String) -> impl IntoView {
    let busy = form.connecting().attempt.busy;
    view! {
        <Button icon="check" on:click=move |_| form.use_folder(path.clone()) attr:disabled=move || busy.get()>
            {move || if busy.get() { "Connecting…" } else { "Use this folder" }}
        </Button>
    }
}

/// The folders inside, as rows.
#[component]
fn Folders(form: Form, folders: Vec<FolderEntry>) -> impl IntoView {
    if folders.is_empty() {
        return view! { <p class="wa-connect__text">"No folders in here."</p> }.into_any();
    }
    let rows = folders.into_iter().map(|folder| {
        let path = folder.path;
        view! {
            <li>
                <button type="button" class="wa-folders__row" on:click=move |_| form.go(Some(path.clone()))>
                    <Icon name="folder" />
                    <span class="wa-folders__name">
                        {folder.name}
                        {signs(folder.signs).map(|sign| view! { <span class="wa-folders__sign">{sign}</span> }).collect_view()}
                    </span>
                    <Icon name="chevron_right" />
                </button>
            </li>
        }
    });
    view! { <ul class="wa-folders" aria-label="Folders in here">{rows.collect_view()}</ul> }
        .into_any()
}
