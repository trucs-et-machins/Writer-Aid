//! "List | Visual": the two timelines. The choice is kept, and `/timeline` (the binder
//! bar's Timeline) opens the one last used.

use leptos::prelude::{IntoView, RwSignal, component, view};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;

use super::memory::{self, Mode};
use crate::components::Segmented;

/// The switch, on the timeline shown as `mode`.
#[component]
pub fn ViewSwitch(
    /// The timeline on screen.
    mode: Mode,
) -> impl IntoView {
    memory::keep(|k| k.mode = mode);
    let navigate = use_navigate();
    let go = move |picked: Mode| {
        let to = match picked {
            Mode::List => "/timeline",
            Mode::Visual => "/timeline/visual",
        };
        if picked != mode {
            memory::keep(|k| k.mode = picked);
            navigate(to, NavigateOptions::default());
        }
    };
    let options = vec![(Mode::List, "List"), (Mode::Visual, "Visual")];
    view! { <Segmented label="Timeline view" options=options selected=RwSignal::new(mode) on_select=go /> }
}

/// On the list: goes on to the visual timeline when that was the last one used.
pub fn follow_last() {
    if memory::kept().mode == Mode::Visual {
        let replace = NavigateOptions {
            replace: true,
            ..NavigateOptions::default()
        };
        use_navigate()(memory::last_href(), replace);
    }
}
