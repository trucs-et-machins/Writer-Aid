//! The top app bar of a pane: back arrow, title with an overline, actions.

use leptos::prelude::{
    Callable, Callback, Children, ClassAttribute, ElementChild, Get, IntoAny, IntoView, MaybeProp,
    OnAttribute, TextProp, component, view,
};

use super::IconButton;

/// A pane's top bar. The back arrow shows on compact windows only (the rail navigates
/// elsewhere); children are the action buttons on the right.
#[component]
pub fn TopBar(
    /// The title.
    #[prop(into)]
    title: TextProp,
    /// A small line above the title, such as "Chapter 1 · Scene 2".
    #[prop(optional, into)]
    overline: MaybeProp<String>,
    /// Where the back arrow leads; no arrow without it.
    #[prop(optional, into)]
    back: Option<String>,
    /// Makes the title a button that runs this (the map's rename).
    #[prop(optional)]
    on_title: Option<Callback<()>>,
    /// Action buttons.
    #[prop(optional)]
    children: Option<Children>,
) -> impl IntoView {
    view! {
        <header class="wa-topbar">
            {back.map(|href| view! {
                <IconButton icon="arrow_back" label="Back" href=href class="wa-topbar__back" />
            })}
            <h1 class="wa-topbar__title">
                {move || overline.get().map(|text| view! {
                    <span class="wa-topbar__overline">{text}</span>
                })}
                {move || {
                    let text = title.get();
                    match on_title {
                        Some(run) => view! {
                            <button type="button" class="wa-topbar__title-button" on:click=move |_| run.run(())>{text}</button>
                        }.into_any(),
                        None => text.into_any(),
                    }
                }}
            </h1>
            {children.map(|actions| view! { <div class="wa-topbar__actions">{actions()}</div> })}
        </header>
    }
}
