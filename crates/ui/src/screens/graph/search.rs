//! "Find on the graph": a box that finds a drawn page by title and glides to it.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, IntoView, Memo,
    OnAttribute, PropAttribute, RwSignal, Set, Signal, With, component, event_target_value, view,
};
use wa_domain::PageId;
use web_sys::KeyboardEvent;

use super::scene::{Goto, Scene};
use crate::screens::page::text::shown_title;

/// Most matches listed.
const SHOWN: usize = 6;

/// The pages whose title holds `query` (any case): titles that start with it first.
pub fn found(pages: &[(PageId, String)], query: &str) -> Vec<(PageId, String)> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(bool, &(PageId, String))> = pages
        .iter()
        .filter_map(|page| {
            let title = page.1.to_lowercase();
            title
                .contains(&needle)
                .then(|| (!title.starts_with(&needle), page))
        })
        .collect();
    hits.sort_by_key(|(later, _)| *later);
    hits.into_iter()
        .take(SHOWN)
        .map(|(_, page)| page.clone())
        .collect()
}

/// The search box over the drawn pages.
#[component]
pub fn GraphSearch(
    /// The drawn pages: id and title.
    pages: Signal<Vec<(PageId, String)>>,
    /// The screen's shared state.
    scene: Scene,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let hits = Memo::new(move |_| pages.with(|pages| found(pages, &query.get())));
    let pick = move |id: PageId| {
        scene.goto.set(Some(Goto::Show(id)));
        query.set(String::new());
    };
    let key = move |event: KeyboardEvent| match event.key().as_str() {
        "Enter" => {
            if let Some((id, _)) = hits.get_untracked().first().cloned() {
                event.prevent_default();
                pick(id);
            }
        },
        "Escape" => query.set(String::new()),
        _ => {},
    };
    let list = move || {
        let rows = hits.get();
        (!rows.is_empty()).then(|| {
            let items = rows
                .into_iter()
                .map(|(id, title)| view! {
                    <li><button type="button" class="wa-graph-find__hit" on:click=move |_| pick(id)>{shown_title(&title)}</button></li>
                })
                .collect_view();
            view! { <ul class="wa-graph-find__hits" aria-label="Pages found">{items}</ul> }
        })
    };
    view! {
        <div class="wa-graph-find">
            <input
                class="wa-graph-find__field"
                type="search"
                placeholder="Find on the graph"
                aria-label="Find a page on the graph"
                autocomplete="off"
                prop:value=move || query.get()
                on:input=move |event| query.set(event_target_value(&event))
                on:keydown=key
            />
            {list}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::found;

    #[test]
    fn titles_that_start_with_the_query_come_first() {
        let id = |n| PageId::from_bytes([n; 16]);
        let pages = vec![
            (id(1), "The Mill at Gullmere".to_owned()),
            (id(2), "Gullmere".to_owned()),
            (id(3), "Iris".to_owned()),
        ];
        let hits: Vec<PageId> = found(&pages, "gull").into_iter().map(|p| p.0).collect();
        assert_eq!(hits, [id(2), id(1)], "starts first");
        assert!(found(&pages, "  ").is_empty(), "nothing asked");
    }
}
