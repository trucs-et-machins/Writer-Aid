//! The end of an interview: how many answers, the questions skipped and still empty, the
//! way back.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, IntoView, Memo,
    OnAttribute, RwSignal, Update, With, WithUntracked, view,
};
use wa_domain::PageId;

use super::Progress;
use super::flow::{Question, Walk};
use crate::components::{Button, ButtonStyle, Icon};
use crate::screens::page::session::PageState;
use crate::screens::page::sheet::changes::answered as holds;

/// "5 of 6 questions answered", or a word for none and all.
pub fn summary(answered: usize, asked: usize) -> String {
    match answered {
        0 => "Nothing answered yet.".to_owned(),
        all if all >= asked => "Every question answered.".to_owned(),
        some => format!("{some} of {asked} questions answered."),
    }
}

/// The finish screen.
pub fn finish(
    state: PageState,
    walk: RwSignal<Walk>,
    asked: Memo<Vec<Question>>,
    id: PageId,
) -> impl IntoView {
    let answered = move || {
        let count = asked.with(|asked| {
            state.meta.with(|meta| {
                asked
                    .iter()
                    .filter(|question| holds(meta, &question.key))
                    .count()
            })
        });
        summary(count, asked.with(Vec::len))
    };
    let others = still_empty(state, walk, asked);
    view! {
        <div class="wa-interview wa-interview--done">
            <Progress walk=walk />
            <span class="wa-interview__badge" aria-hidden="true"><Icon name="check" /></span>
            <h2 class="wa-interview__prompt">"Sheet filled in"</h2>
            <p class="wa-interview__summary">{answered}</p>
            {others}
            <div class="wa-interview__nav">
                <Button variant=ButtonStyle::Text icon="arrow_back" on:click=move |_| walk.update(Walk::back)>"Back"</Button>
                <span class="wa-interview__gap"></span>
                <Button variant=ButtonStyle::Text on:click=move |_| walk.update(Walk::restart)>"Start again"</Button>
                <a class="wa-btn wa-btn--filled" href=format!("/page/{id}")>"Back to the page"</a>
            </div>
        </div>
    }
}

/// The questions skipped and still empty, as chips leading back to each.
fn still_empty(
    state: PageState,
    walk: RwSignal<Walk>,
    asked: Memo<Vec<Question>>,
) -> impl IntoView {
    let skipped = walk.with_untracked(Walk::skipped);
    let chips = asked.with_untracked(|asked| {
        skipped
            .into_iter()
            .filter_map(|at| Some((at, asked.get(at)?)))
            .filter(|(_, question)| {
                state
                    .meta
                    .with_untracked(|meta| !holds(meta, &question.key))
            })
            .map(|(at, question)| (at, question.label.clone()))
            .map(|(at, label)| {
                view! {
                    <button type="button" class="wa-chip wa-chip--assist" on:click=move |_| walk.update(|walk| walk.go(at))>
                        {label}
                    </button>
                }
            })
            .collect::<Vec<_>>()
    });
    (!chips.is_empty()).then(|| {
        view! {
            <p class="wa-interview__label">"Skipped, still empty"</p>
            <div class="wa-chip-set wa-interview__skipped">{chips.collect_view()}</div>
        }
    })
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn the_summary_counts_answers() {
        assert_eq!(summary(5, 6), "5 of 6 questions answered.");
        assert_eq!(summary(6, 6), "Every question answered.");
        assert_eq!(summary(0, 6), "Nothing answered yet.");
    }
}
