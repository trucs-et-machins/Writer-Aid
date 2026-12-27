//! A new vault, step two: the 24 recovery words, shown once.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, OnAttribute, PropAttribute, RwSignal, Set, Show, component,
    event_target_checked, view,
};

use super::flow::{Flow, Step};
use crate::components::Button;

/// The numbered words, "I wrote them down", and Continue.
#[component]
pub fn Words(
    /// The screen's state: its recovery words are cleared on Continue. Then the unlock screen
    /// goes on by itself: into the open vault, or to the passphrase if it locked meanwhile.
    flow: Flow,
) -> impl IntoView {
    let kept = RwSignal::new(false);
    let tried = RwSignal::new(false);
    let done = move |_| {
        tried.set(true);
        if kept.get_untracked() {
            flow.words.set(Vec::new());
            flow.step.set(Step::Start);
        }
    };
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-words-title">
            <h2 class="wa-unlock__title" id="wa-words-title" tabindex="-1">"Your 24 recovery words"</h2>
            <p class="wa-unlock__text">
                "If you forget the passphrase, these words are the only way back in. Write them on paper, in order, and keep it somewhere safe."
            </p>
            <WordGrid words=flow.words />
            <label class="wa-check">
                <input
                    type="checkbox"
                    class="wa-check__box"
                    prop:checked=move || kept.get()
                    on:change=move |event| kept.set(event_target_checked(&event))
                />
                "I wrote them down"
            </label>
            <Show when=move || tried.get() && !kept.get()>
                <p class="wa-unlock__error" role="alert">"Tick the box once the words are safe."</p>
            </Show>
            <div class="wa-unlock__actions">
                <Button on:click=done>"Continue"</Button>
            </div>
        </section>
    }
}

/// The words in a numbered grid, in order (shared with the re-key).
#[component]
pub fn WordGrid(
    /// The words, in order.
    words: RwSignal<Vec<String>>,
) -> impl IntoView {
    let items = move || {
        words
            .get()
            .into_iter()
            .zip(1_u32..)
            .map(|(word, number)| {
                view! {
                    <li class="wa-words__item">
                        <span class="wa-words__number">{number}</span>
                        <span class="wa-words__word">{word}</span>
                    </li>
                }
            })
            .collect_view()
    };
    view! { <ol class="wa-words">{items}</ol> }
}
