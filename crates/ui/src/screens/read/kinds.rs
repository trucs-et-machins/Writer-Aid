//! Names and colors of the kinds of marks, shared by the reading view and the queue.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView,
    OnAttribute, RwSignal, Set, Signal, component, view,
};
use wa_domain::MarkKind;

use crate::components::aria_bool;

/// What the writer reads on a kind.
pub const fn kind_name(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Fix => "Fix",
        MarkKind::Cut => "Cut",
        MarkKind::Check => "Check fact",
        MarkKind::Idea => "Idea",
        MarkKind::Good => "Good",
        MarkKind::Setup => "Setup",
        MarkKind::Payoff => "Payoff",
    }
}

/// The class giving a kind its color, such as `wa-markkind--fix`.
pub const fn kind_class(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Fix => "wa-markkind--fix",
        MarkKind::Cut => "wa-markkind--cut",
        MarkKind::Check => "wa-markkind--check",
        MarkKind::Idea => "wa-markkind--idea",
        MarkKind::Good => "wa-markkind--good",
        MarkKind::Setup => "wa-markkind--setup",
        MarkKind::Payoff => "wa-markkind--payoff",
    }
}

/// One button per kind, reading kinds then story kinds; the chosen one is pressed. With
/// `same_family`, only kinds of the chosen one's family show: a mark never changes family.
#[component]
pub fn KindPick(
    /// The chosen kind.
    kind: RwSignal<MarkKind>,
    /// Whether to offer only the chosen kind's family (an existing mark).
    same_family: Signal<bool>,
) -> impl IntoView {
    let buttons = |kinds: &[MarkKind]| {
        kinds
            .iter()
            .copied()
            .map(|each| {
                let hidden = move || same_family.get() && kind.get().is_story() != each.is_story();
                view! {
                    <button
                        type="button"
                        class=format!("wa-markkind {}", kind_class(each))
                        aria-pressed=move || aria_bool(kind.get() == each)
                        hidden=hidden
                        on:click=move |_| kind.set(each)
                    >
                        <span class="wa-markkind__dot"></span>
                        {kind_name(each)}
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <div class="wa-markkinds" role="group" aria-label="Kind of mark">
            {buttons(&MarkKind::ALL)}
            {buttons(&MarkKind::STORY)}
        </div>
    }
}
