//! The request behind a title search: asks for each new text, keeps only the newest reply
//! and acts on a waiting Enter when it comes.

use leptos::prelude::{Effect, Get, GetValue, Set, SetValue, StoredValue, Track};
use leptos::task::spawn_local;
use wa_api::SearchTitles;

use super::TitleSearch;
use crate::state::AppState;

/// Asks for the hits of each new text, and acts on a waiting Enter when they come.
pub(super) fn follow(search: TitleSearch, app: AppState, limit: u32) {
    let query = search.query;
    let latest = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let text = query.get();
        search.again.track();
        search.failed.set(None);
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
                    search.failed.try_set(Some(text));
                    app.toasts.error(&error);
                },
            }
        });
    });
}
