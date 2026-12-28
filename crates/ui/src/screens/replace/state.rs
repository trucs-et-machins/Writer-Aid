//! What is typed, the list it gave, and what was turned on it.

use core::time::Duration;
use std::collections::BTreeSet;

use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, Memo, RwSignal, Set, SetValue, StoredValue, TimeoutHandle,
    UpdateValue, With, WithUntracked, set_timeout_with_handle,
};
use leptos::task::spawn_local;
use wa_api::{FindToReplace, ReplaceList, ReplaceWhat};
use wa_domain::{Match, PageId, usable};

use super::done::Done;
use super::ticks::{Key, carried, rested};
use crate::screens::page::{page_id, saver};
use crate::screens::search::kit::{param, raw_param};
use crate::screens::trash::{follow, is_latest, next};
use crate::state::AppState;

/// How long typing rests before the list is made again.
const PAUSE: Duration = Duration::from_millis(250);

/// A list and what it was made with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The words, where, and how.
    pub what: ReplaceWhat,
    /// The places.
    pub list: ReplaceList,
}

/// Everything the replace screen knows. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
pub struct Replacing {
    /// The words to look for, as typed.
    pub find: RwSignal<String>,
    /// The new words, as typed.
    pub with: RwSignal<String>,
    /// Whole words, and capitals.
    pub how: RwSignal<Match>,
    /// A part of the manuscript; `None` for all of it.
    pub root: RwSignal<Option<PageId>>,
    /// The wiki and notes too.
    pub wiki: RwSignal<bool>,
    /// The list on screen.
    pub shown: RwSignal<Option<Shown>>,
    /// The places the writer turned.
    pub flipped: RwSignal<BTreeSet<Key>>,
    /// What the last replacement did.
    pub done: RwSignal<Option<Done>>,
    /// Whether the words on the form were replaced just now: the next list starts unticked.
    pub rests: StoredValue<bool>,
    /// The message about it, taken away once undone.
    pub toast: StoredValue<Option<u64>>,
    /// Requests on their way.
    pub asked: Asked,
}

/// Requests on their way.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    /// The number of the newest request.
    pub latest: StoredValue<u64>,
    /// The request that waits until typing rests.
    pub timer: StoredValue<Option<TimeoutHandle>>,
}

impl Replacing {
    /// What the address asks for.
    pub fn new(search: &str) -> Self {
        Self {
            find: RwSignal::new(param(search, "q").unwrap_or_default()),
            with: RwSignal::new(param(search, "with").unwrap_or_default()),
            how: RwSignal::new(Match {
                whole_words: true,
                same_case: false,
            }),
            root: RwSignal::new(raw_param(search, "in").and_then(page_id)),
            wiki: RwSignal::new(raw_param(search, "wiki").is_some()),
            shown: RwSignal::new(None),
            flipped: RwSignal::new(BTreeSet::new()),
            done: RwSignal::new(None),
            rests: StoredValue::new(false),
            toast: StoredValue::new(None),
            asked: Asked {
                latest: StoredValue::new(0),
                timer: StoredValue::new(None),
            },
        }
    }

    /// What the form says (tracked); `None` while it cannot be looked for.
    pub fn what(self) -> Option<ReplaceWhat> {
        let what = ReplaceWhat {
            find: self.find.get().trim().to_owned(),
            with: self.with.get().trim_matches(' ').to_owned(),
            how: self.how.get(),
            root: self.root.get(),
            wiki: self.wiki.get(),
        };
        let looks = !what.find.is_empty() && !what.find.contains(char::is_control);
        (looks && usable(&what.with)).then_some(what)
    }

    /// Whether the list on screen is the one for what the form says (tracked).
    pub fn is_current(self) -> bool {
        let what = self.what();
        self.shown
            .with(|shown| shown.as_ref().map(|it| &it.what) == what.as_ref())
    }

    /// Whether the list is there and holds something (tracked).
    pub fn is_ready(self) -> bool {
        self.is_current()
            && self.shown.with(|shown| {
                shown
                    .as_ref()
                    .is_some_and(|shown| !shown.list.pages.is_empty())
            })
    }

    /// Makes the list again whenever the form, a page or the synced book changes.
    pub fn follow(self, app: AppState) {
        let what = Memo::new(move |_| self.what());
        Effect::new(move |before: Option<Option<ReplaceWhat>>| {
            let now = what.get();
            if before.is_some_and(|before| before != now) {
                self.later(app);
            }
            now
        });
        follow(app, move || self.look(app));
    }

    /// Looks once typing rests.
    fn later(self, app: AppState) {
        if let Some(timer) = self.asked.timer.try_update_value(Option::take).flatten() {
            timer.clear();
        }
        let timer = set_timeout_with_handle(move || self.look(app), PAUSE).ok();
        self.asked.timer.set_value(timer);
    }

    /// Makes the list, after what waits to be saved is saved.
    fn look(self, app: AppState) {
        let Some(find) = self.find.try_get_untracked() else {
            return;
        };
        let ticket = next(self.asked.latest);
        let Some(what) = leptos::prelude::untrack(move || self.what()) else {
            if find.trim().is_empty() {
                self.shown.set(None);
            }
            return;
        };
        spawn_local(async move {
            saver::settled().await;
            let reply = app.call(&FindToReplace { what: what.clone() }).await;
            if !is_latest(self.asked.latest, ticket) {
                return;
            }
            match reply {
                Ok(list) => self.take(Shown { what, list }),
                Err(error) => {
                    self.shown.set(None);
                    app.toasts.error(&error);
                },
            }
        });
    }

    /// Shows a new list, with the choices that still hold.
    fn take(self, new: Shown) {
        let same_places = self.shown.with_untracked(|old| {
            old.as_ref().is_some_and(|old| {
                let old = &old.what;
                (&old.find, old.how) == (&new.what.find, new.what.how)
            })
        });
        let same = self
            .shown
            .with_untracked(|old| old.as_ref().is_some_and(|old| old.what == new.what));
        let rests = self.rests.get_value();
        self.rests.set_value(false);
        let kept = if rests && same {
            rested(&new.list.pages)
        } else if same_places && !rests {
            self.flipped
                .with_untracked(|old| carried(old, &new.list.pages))
        } else {
            BTreeSet::new()
        };
        if self.flipped.with_untracked(|old| *old != kept) {
            self.flipped.set(kept);
        }
        if self.shown.with_untracked(|old| old.as_ref() != Some(&new)) {
            self.shown.set(Some(new));
        }
    }
    /// Takes in what happened: after a replacement the next list starts unticked, after an
    /// undo as at first. Does nothing once the screen is gone.
    pub fn tell(self, done: Done) {
        let replaced = matches!(done, Done::Replaced(_));
        if self.done.try_set(Some(done)).is_some() {
            return;
        }
        self.rests.set_value(replaced);
        if !replaced {
            self.flipped.set(BTreeSet::new());
        }
    }
}
