//! One cut (`/trash/cuts/:id`): the whole passage as plain text, and what to do with it.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, Memo, RwSignal, Set,
    With, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate, use_params_map};
use wa_api::{CutEntry, CutPage};
use wa_domain::CutId;

use super::putback::{self, PutBack};
use super::text::{leaving, meta, stuck, title};
use super::{actions, list_href, load, page_in};
use crate::clock;
use crate::components::{Button, ButtonStyle, EmptyState, Menu, MenuItem, TopBar};
use crate::platform::clipboard;
use crate::screens::PaneBody;
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::page_href;
use crate::state::use_app;

/// The cut an address names: an id, or in the demo `demo:<n>`, the nth of the list from 0.
fn find(cuts: &[CutEntry], raw: &str) -> Option<CutEntry> {
    let nth = raw.strip_prefix("demo:").filter(|_| cfg!(feature = "demo"));
    if let Some(at) = nth.and_then(|at| at.parse::<usize>().ok()) {
        return cuts.get(at).cloned();
    }
    let id = raw.parse::<CutId>().ok()?;
    cuts.iter().find(|cut| cut.id == id).cloned()
}

/// The reading screen.
#[component]
pub fn CutScreen() -> impl IntoView {
    let app = use_app();
    let jar = load(app);
    let params = use_params_map();
    let back = list_href(page_in(&use_location().search.get_untracked()));
    let up = back.clone();
    let cut = Memo::new(move |_| {
        let raw = params.with(|it| it.get("id")).unwrap_or_default();
        jar.with(|jar| jar.as_ref().map(|jar| find(&jar.cuts, &raw)))
    });
    let heading = move || {
        cut.get()
            .flatten()
            .map_or_else(|| "Cut".to_owned(), |cut| title(&cut))
    };
    let body = move || match cut.get() {
        None => EitherOf3::A(view! { <p class="wa-trash__count">"Opening the cut…"</p> }),
        Some(None) => EitherOf3::B(view! {
            <EmptyState icon="history" title="Not in the jar" body="This cut is back on a page, was kept as a note or deleted, or its 90 days are over.">
                <a class="wa-btn wa-btn--tonal" href=super::HREF>"Show all cuts"</a>
            </EmptyState>
        }),
        Some(Some(cut)) => EitherOf3::C(view! { <Passage cut=cut up=up.clone() /> }),
    };
    view! {
        <TopBar title=heading overline="Cut" back=back />
        <PaneBody>
            <div class="wa-trash">{body}</div>
        </PaneBody>
    }
}

/// The passage, what is known about it, and its actions.
#[component]
fn Passage(
    /// The cut.
    cut: CutEntry,
    /// The list to go back to.
    up: String,
) -> impl IntoView {
    let under = cut.under.as_deref().map(shown_title);
    let last = leaving(cut.days_left);
    let held = stuck(cut.now);
    let about = meta(&cut, clock::now());
    let text = cut.text.clone();
    view! {
        <a class="wa-trash__up" href=up.clone()>"All cuts"</a>
        <header class="wa-trash__about">
            <p class="wa-trash__place">{about}</p>
            {under.map(|line| view! { <p class="wa-trash__place">{line}</p> })}
            {last.map(|line| view! { <p class="wa-cuts__leaving">{line}</p> })}
            {held.map(|line| view! { <p class="wa-trash__place">{line}</p> })}
            <Actions cut=cut up=up />
        </header>
        <article class="wa-trash__paper">
            <div class="wa-trash__body">{text}</div>
        </article>
    }
}

/// Put back, Copy, Keep as a note, and Delete now behind the menu.
#[component]
fn Actions(
    /// The cut.
    cut: CutEntry,
    /// Where to go once it left the jar.
    up: String,
) -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let busy = RwSignal::new(false);
    let id = cut.id;
    let leave = move |left: bool| {
        if busy.try_set(false).is_none() && left {
            navigate(&up, NavigateOptions::default());
        }
    };
    let begin = move || !busy.get_untracked() && busy.try_set(true).is_none();
    let (after_note, after_delete) = (leave.clone(), leave);
    let open_page = use_navigate();
    let back = (cut.now == CutPage::Here).then(|| PutBack::of(&cut));
    view! {
        <div class="wa-trash__choices">
            {back.map(|back| view! {
                <Button variant=ButtonStyle::Tonal icon="undo" on:click=move |_| {
                    putback::ask(back.clone());
                    open_page(&page_href(back.page), NavigateOptions::default());
                }>"Put back"</Button>
            })}
            <Button variant=ButtonStyle::Text on:click=move |_| clipboard::copy_told(app, &cut.text)>"Copy"</Button>
            <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=move |_| {
                if begin() {
                    actions::to_note(app, id, after_note.clone());
                }
            }>"Keep as a note"</Button>
            <Menu label="More">
                <MenuItem icon="delete" label="Delete now" danger=true on:click={
                    let after = after_delete.clone();
                    move |_| {
                        if begin() {
                            actions::delete(app, id, after.clone());
                        }
                    }
                } />
            </Menu>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::CutPage;

    use super::find;
    use crate::screens::cuts::text::tests::cut;

    #[test]
    fn an_address_names_one_cut() {
        let cuts = [cut(CutPage::Here)];
        let raw = cuts[0].id.to_string();
        assert_eq!(find(&cuts, &raw), Some(cuts[0].clone()));
        assert_eq!(find(&[], &raw), None, "gone");
        assert_eq!(find(&cuts, "nonsense"), None);
        let nth = find(&cuts, "demo:0").is_some();
        assert_eq!(nth, cfg!(feature = "demo"), "only in the demo");
    }
}
