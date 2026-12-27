//! The title and synopsis typed on a card, saved as they are typed.
//!
//! One save at a time. Each goes over exactly what the card showed or last saved, so a
//! version from elsewhere is kept as a copy, never written over. A failed save waits here
//! and goes out again with the next one, before a split or merge, and before a lock.

pub mod queue;

use std::cell::RefCell;

use leptos::task::spawn_local;
use wa_api::{ApiError, EditableMeta, GetPage, SaveMeta};
use wa_domain::PageId;

pub use self::queue::Words;
use self::queue::{Draft, Drafts};
use crate::backend::LocalFuture;
use crate::screens::page::{changes, saver};
use crate::state::AppState;

/// How long [`settled`] waits at most, in 50 ms steps.
const SETTLE_STEPS: u32 = 60;

thread_local! {
    static DRAFTS: RefCell<Drafts> = RefCell::new(Drafts::default());
}

fn with_drafts<T>(change: impl FnOnce(&mut Drafts) -> T) -> Option<T> {
    DRAFTS.with(|cell| cell.try_borrow_mut().ok().map(|mut it| change(&mut it)))
}

/// Whether something typed on a card is not saved.
pub fn waiting() -> bool {
    with_drafts(|drafts| drafts.held.iter().any(Draft::unsaved)).unwrap_or(true)
}

/// Opens the card of `id`, which says `shown`; answers what its fields start with.
pub fn open(id: PageId, shown: &Words) -> Words {
    with_drafts(|drafts| drafts.open(id, shown)).unwrap_or_else(|| shown.clone())
}

/// Notes what the open card of `id` says now; [`flush`] saves it.
pub fn change(id: PageId, now: Words) {
    with_drafts(|drafts| drafts.change(id, now));
}

/// Closes the card of `id`, and saves it.
pub fn close(app: AppState, id: PageId) {
    with_drafts(|drafts| drafts.close(id));
    pump(app);
}

/// Sends what waits, again if it failed before.
pub fn retry(app: AppState) {
    pump(app);
}

/// Sends what waits, and resolves once it is saved or a save failed (after three seconds
/// at most).
pub fn flush(app: AppState) -> LocalFuture<()> {
    pump(app);
    settled()
}

/// Resolves once no save is on its way (after three seconds at most).
pub fn settled() -> LocalFuture<()> {
    Box::pin(async {
        for _step in 0..SETTLE_STEPS {
            if with_drafts(|drafts| !drafts.busy).unwrap_or(true) {
                return;
            }
            let _slept: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue> =
                saver::sleep(50).await;
        }
    })
}

fn pump(app: AppState) {
    let Some(draft) = with_drafts(Drafts::take).flatten() else {
        return;
    };
    spawn_local(async move {
        let result = send(app, &draft).await;
        if let Err(error) = &result {
            app.toasts.error(error);
        }
        let more = with_drafts(|drafts| drafts.finished(&draft, result.is_ok()));
        if result.is_ok() {
            changes::bump();
            app.refresh_titles();
            app.refresh_sync();
        }
        if more == Some(true) {
            pump(app);
        }
    });
}

/// Saves one draft over the page's other details as they are now.
fn send(app: AppState, draft: &Draft) -> LocalFuture<Result<(), ApiError>> {
    let (id, base, now) = (draft.id, draft.base.clone(), draft.now.clone());
    Box::pin(async move {
        let view = app.call(&GetPage { id }).await?;
        let details = EditableMeta::of(&view.page.meta);
        let with = |words: Words| EditableMeta {
            title: words.title,
            synopsis: words.synopsis,
            ..details.clone()
        };
        let call = SaveMeta {
            id,
            meta: with(now),
            base: with(base),
        };
        app.call(&call).await.map(|_saved| ())
    })
}
