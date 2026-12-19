//! "Your words": the words added to the spelling dictionary, with a search box and a way to
//! remove one added by mistake (on every device once synced).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, RwSignal,
    Show, component, view,
};

use crate::components::{FieldKind, IconButton, TextField};
use crate::state::{use_app, use_dictionary};

/// The added words matching `query`, ignoring case.
fn matching(words: Vec<String>, query: &str) -> Vec<String> {
    let query = query.trim().to_lowercase();
    words
        .into_iter()
        .filter(|word| word.to_lowercase().contains(&query))
        .collect()
}

/// The added words, searchable, each with a × to remove it; hidden while there is none.
#[component]
pub fn YourWords() -> impl IntoView {
    let app = use_app();
    let dictionary = use_dictionary();
    let query = RwSignal::new(String::new());
    let shown = move || matching(dictionary.words(), &query.get());
    let rows = move || {
        shown()
            .into_iter()
            .map(|word| {
                let label = format!("Remove {word}");
                let gone = word.clone();
                view! {
                    <li class="wa-dict-words__word">
                        <span>{word}</span>
                        <IconButton
                            icon="close"
                            label=label
                            on:click=move |_| dictionary.remove(app, gone.clone())
                        />
                    </li>
                }
            })
            .collect_view()
    };
    view! {
        <Show when=move || !dictionary.is_empty()>
            <div class="wa-setting wa-setting--stack">
                <div class="wa-setting__text">
                    <span class="wa-setting__title">"Your words"</span>
                    <span class="wa-setting__detail">"Remove a word added by mistake."</span>
                </div>
                <TextField label="Search your words" value=query kind=FieldKind::Exact icon="search" />
                <Show
                    when=move || !shown().is_empty()
                    fallback=|| view! { <p class="wa-setting__detail">"No word matches."</p> }
                >
                    <ul class="wa-dict-words" aria-label="Your words">{rows}</ul>
                </Show>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::matching;

    #[test]
    fn search_ignores_case_and_spaces() {
        let words = vec![
            "Corvin".to_owned(),
            "Gullmere".to_owned(),
            "Odile".to_owned(),
        ];
        assert_eq!(matching(words.clone(), " co "), ["Corvin"]);
        assert_eq!(matching(words, "").len(), 3);
    }
}
