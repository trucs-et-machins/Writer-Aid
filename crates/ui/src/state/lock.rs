//! Locking from the UI: the lock button, another device's request, and the app's own locks (the
//! computer sleeps, the idle limit). What the screens still hold is saved first.
//!
//! The page editor's text goes through [`AppState::before_lock`]. Text typed in a form that
//! was not sent yet has no page of its own: [`keep`] files it in the Inbox.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::{GetValue, document, on_cleanup};
use leptos::task::spawn_local;
use wa_api::{ApiError, Capture, LockVault, SealCapture, SessionState};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::HtmlElement;

use super::AppState;
use crate::backend::LocalFuture;
use crate::platform;
use crate::screens::page::saver::sleep;

/// What the writer reads when a lock came while a form was open.
const KEPT: &str = "What you were typing is in the Inbox.";
/// How long a lock waits for calls on their way, in steps of 20 ms.
const CALL_STEPS: u32 = 50;

/// Answers the text a form holds and did not send; `None` or blank if there is none.
type Typed = Rc<dyn Fn() -> Option<String>>;

thread_local! {
    /// The forms to ask before a lock.
    static FORMS: RefCell<Vec<(u32, Typed)>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u32> = const { Cell::new(0) };
    /// A lock is under way.
    static BUSY: Cell<bool> = const { Cell::new(false) };
    /// How often the vault was found locked: a lock under way then has nothing left to do.
    static LOCKS: Cell<u32> = const { Cell::new(0) };
    /// What was filed for which form since the vault opened, so a second try files it once.
    static FILED: RefCell<Vec<(u32, String)>> = const { RefCell::new(Vec::new()) };
    /// How many calls wait for their answer.
    static CALLS: Cell<u32> = const { Cell::new(0) };
}

/// For as long as the calling component is on screen: files the text `typed` answers in the
/// Inbox before a lock, since the form goes with the screen.
pub fn keep(typed: impl Fn() -> Option<String> + 'static) {
    let id = NEXT.with(|next| next.replace(next.get().wrapping_add(1)));
    let typed: Typed = Rc::new(typed);
    FORMS.with_borrow_mut(|forms| forms.push((id, typed)));
    on_cleanup(move || {
        FORMS.with_borrow_mut(|forms| forms.retain(|(form, _typed)| *form != id));
    });
}

/// The text of a form field that changed since the form opened with `before`.
pub fn changed(now: &str, before: &str) -> Option<String> {
    (!now.trim().is_empty() && now != before).then(|| now.to_owned())
}

/// Files `text` of a form that closes with its page in the Inbox.
pub fn file(app: AppState, text: String) {
    spawn_local(async move {
        match app.call(&Capture { text }).await {
            Ok(_id) => app.toasts.show(KEPT),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The app is about to lock: hides the screen, saves and locks. The app locks by itself soon
/// after, so the cover always goes with the open vault.
pub fn asked(app: AppState) {
    if app.session_state() == Some(SessionState::Unlocked) {
        platform::cover(true);
        start(app);
    }
}

/// The vault is locked: shows the screen again, and forgets the lock that led here.
pub fn over() {
    platform::cover(false);
    LOCKS.set(LOCKS.get().wrapping_add(1));
    FILED.with_borrow_mut(Vec::clear);
    BUSY.set(false);
}

/// Finishes pending saves, locks the vault and goes to the unlock screen. If typed text
/// could not be kept, the vault stays open and the writer reads why.
///
/// Forms go before the page: a page save that fails takes seconds and its text stays in the
/// save queue, while a form's text goes with the screen.
pub fn start(app: AppState) {
    if BUSY.replace(true) {
        return;
    }
    let locks = LOCKS.get();
    let locked = move || LOCKS.get() != locks;
    spawn_local(async move {
        leave_field();
        calls_done().await;
        if locked() {
            return;
        }
        let page = app.before_lock.get_value().map(|flush| flush());
        let kept = file_forms(app).await;
        if let Some(page) = page {
            page.await;
        }
        calls_done().await;
        if locked() {
            return;
        }
        if kept && let Err(error) = app.call(&LockVault).await {
            app.toasts.error(&error);
        }
        if !locked() {
            BUSY.set(false);
            app.refresh_session();
        }
    });
}

/// Takes the cursor out of the field: some fields save only when it leaves them.
fn leave_field() {
    let field = document().active_element();
    if let Some(field) = field.and_then(|field| field.dyn_into::<HtmlElement>().ok()) {
        let _left: Result<(), JsValue> = field.blur();
    }
}

/// Files what every form holds; false if one could not be filed. A vault locked meanwhile
/// takes the text sealed (ADR 0030).
fn file_forms(app: AppState) -> LocalFuture<bool> {
    let forms = FORMS.with_borrow(Clone::clone);
    let typed = forms.iter().filter_map(|(id, typed)| Some((*id, typed()?)));
    let new = |entry: &(u32, String)| {
        !entry.1.trim().is_empty() && !FILED.with_borrow(|filed| filed.contains(entry))
    };
    let entries: Vec<(u32, String)> = typed.filter(new).collect();
    Box::pin(async move {
        for (id, text) in entries {
            let filed = app
                .call(&Capture { text: text.clone() })
                .await
                .map(|_id| ());
            let filed = match filed {
                Err(ApiError::Locked) => {
                    let sealed = app.call(&SealCapture { text: text.clone() }).await;
                    sealed.map(|_counts| ())
                },
                other => other,
            };
            if let Err(error) = filed {
                app.toasts.error(&error);
                return false;
            }
            FILED.with_borrow_mut(|all| all.push((id, text)));
            app.toasts.show(KEPT);
        }
        true
    })
}

/// Counts `call` as on its way until it is answered.
pub fn counted<T: 'static>(call: LocalFuture<T>) -> LocalFuture<T> {
    Box::pin(async move {
        CALLS.with(|calls| calls.set(calls.get().saturating_add(1)));
        let answer = call.await;
        CALLS.with(|calls| calls.set(calls.get().saturating_sub(1)));
        answer
    })
}

/// Waits for the calls on their way, a second at most: one may carry a form's text.
fn calls_done() -> LocalFuture<()> {
    Box::pin(async {
        for step in 0..CALL_STEPS {
            let _slept: Result<JsValue, JsValue> = sleep(if step == 0 { 0 } else { 20 }).await;
            if CALLS.with(Cell::get) == 0 {
                return;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn only_text_the_writer_changed_is_kept() {
        assert_eq!(changed("New", ""), Some("New".to_owned()), "typed");
        assert_eq!(changed("Same", "Same"), None, "untouched");
        assert_eq!(changed(" \n", "Old"), None, "emptied");
    }
}
