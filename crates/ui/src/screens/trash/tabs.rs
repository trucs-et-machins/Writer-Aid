//! "Pages | Cuts": the two halves of the trash screen (ADR 0037).

use leptos::prelude::{ClassAttribute, ElementChild, IntoView, RwSignal, component, view};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;

use crate::components::Segmented;
use crate::screens::cuts;

/// One half of the trash screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// Pages in the trash.
    Pages,
    /// Long cuts kept on this device.
    Cuts,
}

impl Tab {
    /// Its address.
    pub const fn href(self) -> &'static str {
        match self {
            Self::Pages => super::HREF,
            Self::Cuts => cuts::HREF,
        }
    }
}

/// The tabs, on the half shown as `tab`.
#[component]
pub fn Tabs(
    /// The half on screen.
    tab: Tab,
) -> impl IntoView {
    let navigate = use_navigate();
    let go = move |picked: Tab| {
        if picked != tab {
            navigate(picked.href(), NavigateOptions::default());
        }
    };
    let options = vec![(Tab::Pages, "Pages"), (Tab::Cuts, "Cuts")];
    view! {
        <div class="wa-trash__tabs">
            <Segmented label="What the trash shows" options=options selected=RwSignal::new(tab) on_select=go />
        </div>
    }
}
