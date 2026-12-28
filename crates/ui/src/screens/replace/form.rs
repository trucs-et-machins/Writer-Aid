//! The two fields, where to look, and how.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, OnAttribute, PropAttribute, RwSignal, Set, Signal, Update, With,
    component, event_target_value, view,
};
use leptos::task::spawn_local;
use wa_api::{Binder, TreeNode};
use wa_domain::{PageId, usable};

use super::state::Replacing;
use crate::components::{Chip, ChipStyle, TextField};
use crate::screens::page::text::shown_title;
use crate::state::use_app;

/// The value of "The whole book" in the list of parts.
const WHOLE: &str = "";

/// The form.
#[component]
pub fn Form(
    /// The screen.
    state: Replacing,
) -> impl IntoView {
    let refused = Signal::derive(move || state.with.with(|with| !usable(with)));
    let support = move || {
        refused
            .get()
            .then(|| "Links and comments are made of [ ] | and %%. Leave them out.".to_owned())
    };
    let how = state.how;
    view! {
        <div class="wa-replace__form">
            <TextField label="Find" value=state.find autocomplete="off" autofocus=state.find.with(String::is_empty) />
            <TextField label="Replace with" value=state.with autocomplete="off" error=refused support=Signal::derive(support) />
            <div class="wa-replace__how">
            <Scope root=state.root />
            <div class="wa-chip-set" role="group" aria-label="How">
                <Chip
                    variant=ChipStyle::Filter
                    selected=Signal::derive(move || how.get().whole_words)
                    on:click=move |_| how.update(|how| how.whole_words = !how.whole_words)
                >
                    "Whole words"
                </Chip>
                <Chip
                    variant=ChipStyle::Filter
                    selected=Signal::derive(move || how.get().same_case)
                    on:click=move |_| how.update(|how| how.same_case = !how.same_case)
                >
                    "Same capitals"
                </Chip>
                <Chip
                    variant=ChipStyle::Filter
                    selected=state.wiki
                    on:click=move |_| state.wiki.update(|on| *on = !*on)
                >
                    "Wiki and notes too"
                </Chip>
            </div>
            </div>
        </div>
    }
}

/// The part of the manuscript to look in.
#[component]
fn Scope(root: RwSignal<Option<PageId>>) -> impl IntoView {
    let app = use_app();
    let parts = RwSignal::new(Vec::<(PageId, String)>::new());
    spawn_local(async move {
        match app.call(&Binder).await {
            Ok(tree) => {
                let _gone = parts.try_set(options(&tree, root.try_get_untracked().flatten()));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
    let pick = move |event| root.set(event_target_value(&event).parse().ok());
    let chosen = move || {
        root.get()
            .map_or_else(|| WHOLE.to_owned(), |id| id.to_string())
    };
    view! {
        <label class="wa-replace__scope">
            <span>"In"</span>
            <select class="wa-select" aria-label="Where to look" on:change=pick>
                <option value=WHOLE prop:selected=move || chosen() == WHOLE>"The whole manuscript"</option>
                {move || parts
                    .get()
                    .into_iter()
                    .map(|(id, label)| {
                        let value = id.to_string();
                        let own = value.clone();
                        view! { <option value=value prop:selected=move || chosen() == own>{label}</option> }
                    })
                    .collect_view()}
            </select>
        </label>
    }
}

/// Every page with pages under it, and `chosen`, indented as in the binder.
pub fn options(tree: &[TreeNode], chosen: Option<PageId>) -> Vec<(PageId, String)> {
    fn add(
        nodes: &[TreeNode],
        depth: usize,
        chosen: Option<PageId>,
        out: &mut Vec<(PageId, String)>,
    ) {
        for node in nodes {
            if !node.children.is_empty() || Some(node.page.id) == chosen {
                let title = shown_title(&node.page.title);
                out.push((node.page.id, format!("{}{title}", "\u{2003}".repeat(depth))));
            }
            add(&node.children, depth + 1, chosen, out);
        }
    }
    let mut out = Vec::new();
    add(tree, 0, chosen, &mut out);
    out
}
