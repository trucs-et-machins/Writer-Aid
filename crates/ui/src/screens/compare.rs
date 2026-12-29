//! What changed in a page since a snapshot (`/page/:id/compare/:snapshot`, ADR 0040).
//!
//! It reads as prose: whole paragraphs with the changed words marked, long unchanged stretches
//! folded, and a way from change to change. A changed paragraph can be brought back into the
//! page, and an added one taken out of it. `?with=<snapshot>` compares two snapshots. In the
//! demo `/page/demo:s_arrival/compare/demo:0?revised` compares the newest one.

pub mod actions;
pub mod jump;
pub mod load;
pub mod passage;
pub mod pick;
pub mod plan;
pub mod stay;
pub mod text;
pub mod words;

use leptos::either::EitherOf4;
use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get, GlobalAttributes,
    IntoView, RwSignal, Set, Show, StoredValue, With, WithValue, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_domain::{PageId, SnapshotId};

use self::actions::Done;
use self::load::{Loaded, Shown, address, load};
use self::pick::{Picked, menus};
use self::plan::stops;
use self::text::Text;
use super::PaneBody;
use super::page::text::shown_title;
use super::search::kit::page_href;
use crate::components::{Button, ButtonStyle, EmptyState, Icon, IconButton, TopBar};
use crate::state::use_app;

/// The address that compares `snapshot` with `page` as it is now.
pub fn compare_href(page: PageId, snapshot: SnapshotId) -> String {
    Picked {
        page,
        snapshot,
        with: None,
    }
    .href()
}

/// The comparison screen.
#[component]
pub fn CompareScreen() -> impl IntoView {
    let app = use_app();
    let address = address();
    let loaded = RwSignal::new(Loaded::Waiting);
    let done = Done::new();
    let opened = RwSignal::new(Vec::new());
    let at = RwSignal::new(None::<usize>);
    let drawn = RwSignal::new(1_usize);
    Effect::new(move |_| {
        app.current_page.set(address.with(|it| it.page));
        done.clear();
        opened.set(Vec::new());
        at.set(None);
        drawn.set(1);
    });
    load(app, address, loaded);
    let title = move || {
        loaded.with(|it| match it {
            Loaded::Found(shown) => shown_title(&shown.found.title),
            Loaded::Waiting | Loaded::Missing | Loaded::Failed => "Snapshot".to_owned(),
        })
    };
    let home = move || {
        let page = address.with(|it| it.page);
        page.map_or_else(|| "/binder".to_owned(), page_href)
    };
    let body = move || match loaded.get() {
        Loaded::Waiting => EitherOf4::A(view! { <p class="wa-compare__also">"Comparing…"</p> }),
        Loaded::Failed => EitherOf4::D(view! {
            <p class="wa-compare__also">"This could not be compared just now. Go back to the page and try again."</p>
        }),
        Loaded::Missing => EitherOf4::B(view! {
            <EmptyState icon="history" title="Nothing to compare" body="This page or its snapshot is not here any more.">
                <a class="wa-btn wa-btn--tonal" href="/binder">"Open the binder"</a>
            </EmptyState>
        }),
        Loaded::Found(shown) => EitherOf4::C(view! {
            <Head shown=shown.clone() />
            <Bar shown=shown.clone() done=done at=at />
            <article class="wa-compare__page"><Text shown=shown done=done opened=opened at=at drawn=drawn /></article>
        }),
    };
    view! {
        {move || view! { <TopBar title=title() overline="What changed" back=home() /> }}
        <PaneBody>
            <div class="wa-compare">
                <a class="wa-btn wa-btn--tonal wa-compare__up" href=home><Icon name="arrow_back" />"Back to the page"</a>
                {body}
            </div>
        </PaneBody>
    }
}

/// Which versions, how much changed, and how to read the marks.
#[component]
fn Head(
    /// The comparison.
    shown: Shown,
) -> impl IntoView {
    let navigate = use_navigate();
    let choose = Callback::new(move |picked: Picked| {
        let options = NavigateOptions {
            replace: true,
            ..NavigateOptions::default()
        };
        navigate(&picked.href(), options);
    });
    let also = words::also(&shown.found);
    let unsaved = shown.unsaved.then_some(
        "Some of your writing on this page is not saved yet, so it is not in this comparison.",
    );
    view! {
        <header class="wa-compare__head">
            {menus(shown.picked, shown.list, choose)}
            <p class="wa-compare__summary" role="status">{words::summary(&shown.found)}</p>
            {also.into_iter().map(|line| view! { <p class="wa-compare__also">{line}</p> }).collect_view()}
            {unsaved.map(|line| view! { <p class="wa-compare__also">{line}</p> })}
            <p class="wa-compare__also"><del>"Struck through"</del>": removed. "<ins>"Underlined"</ins>": added."</p>
        </header>
    }
}

/// Stays in view: where the reader is among the changes, the way to the next, and Undo.
#[component]
fn Bar(
    /// The comparison.
    shown: Shown,
    /// What was brought back.
    done: Done,
    /// The passage the reader went to last.
    at: RwSignal<Option<usize>>,
) -> impl IntoView {
    let app = use_app();
    let stops = StoredValue::new(stops(&shown.found.text.passages));
    let count = stops.with_value(Vec::len);
    let now = move || stops.with_value(|stops| stops.binary_search(&at.get()?).ok());
    let step = move |forward| {
        stops.with_value(|stops| jump::step(stops, at, forward));
    };
    let steps = (count > 0).then(|| {
        view! {
            <IconButton icon="expand_more" label="Previous change" class="wa-compare__previous" on:click=move |_| step(false) />
            <IconButton icon="expand_more" label="Next change" on:click=move |_| step(true) />
        }
    });
    view! {
        <div class="wa-compare__bar">
            <span class="wa-compare__position">{move || words::position(now(), count)}</span>
            <Show when=move || done.any()>
                <Button variant=ButtonStyle::Text icon="undo" on:click=move |_| done.undo_last(app)>"Undo"</Button>
            </Show>
            {steps}
        </div>
    }
}
