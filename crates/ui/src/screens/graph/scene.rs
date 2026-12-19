//! What the graph screen shares with its stage, card, panel and bar; it outlives each
//! reload of the graph. Previews of pages are kept in memory only, while the screen is open.

use std::collections::{BTreeMap, BTreeSet};

use leptos::prelude::{Memo, RwSignal, Set, StoredValue, Update, UpdateValue, WithUntracked};
use leptos::task::spawn_local;
use wa_api::{AllRelations, GetPage};
use wa_domain::PageId;

use super::memory::Lines;
use super::preview::{Preview, preview};
use super::select::Selection;
use super::ties::{Tie, link_form, ties};
use crate::screens::page::details::relations::form::Form;
use crate::state::AppState;

/// Where the stage should move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goto {
    /// Glide to a page's dot and point at it.
    Show(PageId),
    /// Glide to it, then draw the graph around it.
    Centre(PageId),
}

/// The screen's shared state.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// The page in the panel and the page with a card.
    pub pick: RwSignal<Selection>,
    /// Every relationship, for the words on lines and cards.
    pub ties: RwSignal<Vec<Tie>>,
    /// Previews fetched so far.
    pub previews: RwSignal<BTreeMap<PageId, Preview>>,
    /// Previews asked for (answered or not).
    pub asked: StoredValue<BTreeSet<PageId>>,
    /// Which lines show.
    pub lines: RwSignal<Lines>,
    /// Where the stage should move next.
    pub goto: RwSignal<Option<Goto>>,
    /// The page in the middle, if any.
    pub centre: Memo<Option<PageId>>,
    /// The relationship dialog: open, and what it holds.
    pub dialog: (RwSignal<bool>, RwSignal<Form>),
}

impl Scene {
    /// A new scene around `centre`.
    pub fn new(centre: Memo<Option<PageId>>, lines: Lines) -> Self {
        Self {
            pick: RwSignal::new(Selection::default()),
            ties: RwSignal::new(Vec::new()),
            previews: RwSignal::new(BTreeMap::new()),
            asked: StoredValue::new(BTreeSet::new()),
            lines: RwSignal::new(lines),
            goto: RwSignal::new(None),
            centre,
            dialog: (RwSignal::new(false), RwSignal::new(Form::default())),
        }
    }

    /// Fetches the preview of `id` once (until [`Scene::forget`]).
    pub fn want(self, app: AppState, id: PageId) {
        let fresh = self
            .asked
            .try_update_value(|asked| asked.insert(id))
            .unwrap_or(false);
        if !fresh {
            return;
        }
        spawn_local(async move {
            let Ok(view) = app.call(&GetPage { id }).await else {
                self.asked.update_value(|asked| _ = asked.remove(&id));
                return;
            };
            let shown = app.titles.with_untracked(|titles| preview(&view, titles));
            let _kept = self.previews.try_update(|all| all.insert(id, shown));
        });
    }

    /// Drops every preview (pages changed); the open ones are fetched again.
    pub fn forget(self) {
        self.asked.update_value(BTreeSet::clear);
        self.previews.set(BTreeMap::new());
    }

    /// Fetches every relationship again.
    pub fn load_ties(self, app: AppState) {
        spawn_local(async move {
            match app.call(&AllRelations).await {
                Ok(groups) => {
                    let _kept = self.ties.try_set(ties(&groups));
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    }

    /// Opens the relationship dialog for a link from one page to another (or, without
    /// `to`, to a page still to pick).
    pub fn relate(self, from: PageId, to: Option<PageId>) {
        let form = match to {
            Some(to) => link_form(from, to),
            None => Some(Form::new(from)),
        };
        if let Some(form) = form {
            self.dialog.1.set(form);
            self.dialog.0.set(true);
        }
    }
}
