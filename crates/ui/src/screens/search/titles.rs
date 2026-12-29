//! Title search as the writer types: hits with highlights, arrow keys, and Enter.
//!
//! Enter opens the highlighted row once the reply to exactly what is typed has come. Until then
//! it waits, and a waiting Enter is dropped when the writer types more or the field closes.
//! Rows of the previous answer stay on screen meanwhile, so the list does not blink.

mod open;
mod pick;
mod setup;

use std::rc::Rc;

use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, LocalStorage, RwSignal, Set, SetValue, StoredValue, With,
    WithUntracked, WithValue,
};
use leptos::task::spawn_local;
use wa_api::{SearchTitles, TitleHit};

pub use self::open::open_choice;
use self::pick::kept;
pub use self::pick::{Choice, KeyOutcome, Pick, offers_create, pick};
pub use self::setup::{Keep, Setup};
use crate::state::AppState;

/// Enter pressed for a query: waiting for its reply, or already acted on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    /// Waiting for the reply to the query.
    Waiting,
    /// Acted for the query; a second Enter does nothing.
    Acted,
}

/// The title search behind one field: the query, its hits and the highlighted row.
#[derive(Clone, Copy, Debug)]
pub struct TitleSearch {
    /// What the writer typed.
    query: RwSignal<String>,
    /// Hits of the last reply, best first; read them through [`TitleSearch::shown`].
    hits: RwSignal<Vec<TitleHit>>,
    /// The highlighted row; one past the hits means the "Create" row.
    active: RwSignal<usize>,
    /// The text the hits answer, if they are an answer at all.
    answered: RwSignal<Option<String>>,
    /// The Enter pressed for a query, if any.
    intent: RwSignal<Option<(Intent, String)>>,
    /// The field's settings, reachable only while the field is alive.
    setup: StoredValue<Rc<Setup>, LocalStorage>,
}

impl TitleSearch {
    /// Follows `query` with the field's `setup`; only the newest reply is kept.
    pub fn new(app: AppState, query: RwSignal<String>, setup: Setup) -> Self {
        let limit = setup.limit;
        let search = Self {
            query,
            hits: RwSignal::new(Vec::new()),
            active: RwSignal::new(0),
            answered: RwSignal::new(None),
            intent: RwSignal::new(None),
            setup: StoredValue::new_local(Rc::new(setup)),
        };
        let latest = StoredValue::new(0_u64);
        Effect::new(move |_| {
            let text = query.get();
            let ticket = latest.get_value().wrapping_add(1);
            latest.set_value(ticket);
            search.active.set(0);
            search.forget_enter_for_other(&text);
            if text.trim().is_empty() {
                search.hits.set(Vec::new());
                search.answered.set(None);
                return;
            }
            spawn_local(async move {
                let reply = app
                    .call(&SearchTitles {
                        query: text.clone(),
                        limit,
                    })
                    .await;
                if latest.try_get_value() != Some(ticket) {
                    return;
                }
                match reply {
                    Ok(hits) => {
                        search.hits.try_set(hits);
                        search.answered.try_set(Some(text.clone()));
                        search.settle(&text);
                    },
                    Err(error) => {
                        search.hits.try_set(Vec::new());
                        search.answered.try_set(None);
                        search.intent.try_set(None);
                        app.toasts.error(&error);
                    },
                }
            });
        });
        search
    }

    /// What the writer typed.
    pub const fn query(self) -> RwSignal<String> {
        self.query
    }

    /// The highlighted row; one past the hits means the "Create" row.
    pub const fn active(self) -> RwSignal<usize> {
        self.active
    }

    /// Whether the hits are the answer to what is typed (tracked).
    pub fn current(self) -> bool {
        let query = self.query.get();
        self.answered
            .with(|answered| answered.as_deref() == Some(query.as_str()))
    }

    /// The hits that may be shown and clicked, from the last reply (tracked).
    pub fn shown(self) -> Vec<TitleHit> {
        let keep = self.setup.with_value(|setup| Rc::clone(&setup.keep));
        self.hits.with(|hits| kept(hits, keep.as_ref()))
    }

    /// Whether the "Create" row shows (tracked): no shown title or other name is equal.
    pub fn offers_create(self) -> bool {
        let query = self.query.get();
        let create = self.setup.with_value(|setup| setup.create);
        create && offers_create(&query, &self.shown())
    }

    /// Whether the last reply answers what is typed now, so "Create" may be acted on.
    pub fn answers_now(self) -> bool {
        let query = self.query.get_untracked();
        self.answered
            .with_untracked(|answered| answered.as_deref() == Some(query.as_str()))
    }

    /// Handles a key pressed in the field: arrows move the highlight, Enter opens it.
    pub fn key(self, key: &str) -> KeyOutcome {
        match key {
            "Enter" => self.enter(),
            "ArrowDown" => self.step(true),
            "ArrowUp" => self.step(false),
            _ => return KeyOutcome::Ignored,
        }
        KeyOutcome::Handled
    }

    /// Enter: opens the choice now, or waits for the reply to what is typed.
    pub fn enter(self) {
        let text = self.query.get_untracked();
        if self
            .intent
            .get_untracked()
            .is_some_and(|(_, for_text)| for_text == text)
        {
            return;
        }
        match self.choose(&text) {
            Pick::Wait => {
                self.intent.try_set(Some((Intent::Waiting, text)));
            },
            Pick::Open(choice) => self.open(Intent::Acted, text, choice),
            Pick::Nothing => {},
        }
    }

    /// Forgets an Enter pressed for any other text than `text`.
    fn forget_enter_for_other(self, text: &str) {
        let other = self
            .intent
            .with_untracked(|intent| intent.as_ref().is_some_and(|(_, typed)| typed != text));
        if other {
            self.intent.set(None);
        }
    }

    /// Drops a waiting Enter, for a field that closed or a tab that was left.
    pub fn cancel(self) {
        self.intent.try_set(None);
    }

    /// Once the reply to `text` is in, a waiting Enter for it opens the choice.
    fn settle(self, text: &str) {
        let waiting = self
            .intent
            .try_get_untracked()
            .flatten()
            .is_some_and(|(kind, for_text)| kind == Intent::Waiting && for_text == text);
        if !waiting {
            return;
        }
        match self.choose(text) {
            Pick::Open(choice) => self.open(Intent::Acted, text.to_owned(), choice),
            Pick::Wait | Pick::Nothing => {
                self.intent.try_set(None);
            },
        }
    }

    /// What Enter does for `text` now, from the newest answer; `Nothing` once the field is gone.
    fn choose(self, text: &str) -> Pick {
        let Some(setup) = self.setup.try_get_value() else {
            return Pick::Nothing;
        };
        let answered = self.answered.try_get_untracked().flatten();
        let at = self.active.try_get_untracked().unwrap_or(0);
        self.hits
            .try_with_untracked(|hits| {
                let rows = kept(hits, setup.keep.as_ref());
                pick(text, answered.as_deref(), &rows, setup.create, at)
            })
            .unwrap_or(Pick::Nothing)
    }

    /// Records the Enter for the query and hands the choice to the field's owner.
    fn open(self, kind: Intent, text: String, choice: Choice) {
        self.intent.try_set(Some((kind, text)));
        if let Some(setup) = self.setup.try_get_value() {
            (setup.on_choose)(choice);
        }
    }

    /// Moves the highlight over the rows shown; nothing moves while they are not current.
    fn step(self, down: bool) {
        if !self.answers_now() {
            return;
        }
        let count = self.shown().len() + usize::from(self.offers_create());
        if count == 0 {
            return;
        }
        let at = self.active.get_untracked();
        self.active.set(if down {
            (at + 1) % count
        } else {
            (at + count - 1) % count
        });
    }
}
