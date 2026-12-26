//! The sealed inbox's counts (ADR 0030), kept in one signal provided by the app root.
//!
//! `inbox.sealed` and `inbox.seal` answer the whole [`SealedInbox`]; a `share.take` that
//! sealed text only asks for a fresh answer. So the lock screen and the notice after an unlock
//! always read the same numbers.

use leptos::prelude::{Get, RwSignal, Set, With, provide_context, use_context};
use wa_api::{GetSealedInbox, SealedInbox};

use crate::screens::search::kit::count;
use crate::state::AppState;

/// The sealed counts, from context (see [`provide`]).
#[derive(Clone, Copy, Debug)]
pub struct Sealing(pub RwSignal<SealedInbox>);

/// Makes [`Sealing`] available below; called once by the app root.
pub fn provide() {
    provide_context(Sealing(RwSignal::new(SealedInbox::default())));
}

/// [`Sealing`] from context; a fresh one without a provider (never in the app).
pub fn use_sealing() -> Sealing {
    use_context::<Sealing>().unwrap_or_else(|| Sealing(RwSignal::new(SealedInbox::default())))
}

/// Reloads the counts; works in every state.
pub fn refresh(app: AppState, sealing: Sealing) {
    refresh_then(app, sealing, |_counts| {});
}

/// Reloads the counts, then runs `then` with them.
pub fn refresh_then(app: AppState, sealing: Sealing, then: impl FnOnce(SealedInbox) + 'static) {
    leptos::task::spawn_local(async move {
        if let Ok(counts) = app.call(&GetSealedInbox).await {
            sealing.0.set(counts);
            then(counts);
        }
    });
}

/// Whether a capture can be sealed now (tracked).
pub fn ready(sealing: Sealing) -> bool {
    sealing.0.with(|counts| counts.ready)
}

/// How many sealed captures wait for an unlock (tracked).
pub fn waiting(sealing: Sealing) -> u32 {
    sealing.0.get().waiting
}

/// The lock screen's line about captures waiting; none when there are none.
pub fn waiting_line(waiting: u32) -> Option<String> {
    (waiting > 0).then(|| {
        let counted = count(to_usize(waiting), "capture", "captures");
        let (verb, pronoun) = if waiting == 1 {
            ("waits", "it")
        } else {
            ("wait", "them")
        };
        format!("{counted} {verb} here, sealed. Unlock to file {pronoun} in the Inbox.")
    })
}

/// The notice after an unlock for sealed captures that could not be opened; none if all could.
pub fn unreadable_line(unreadable: u32) -> Option<String> {
    (unreadable > 0).then(|| {
        let counted = count(to_usize(unreadable), "sealed capture", "sealed captures");
        let (verb, kept) = if unreadable == 1 {
            ("could not", "is kept")
        } else {
            ("could not", "are kept")
        };
        format!("{counted} {verb} be opened and {kept} on this device.")
    })
}

/// A count as a `usize`, for the wording helpers.
fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::{unreadable_line, waiting_line};

    #[test]
    fn the_lock_screen_counts_captures_waiting() {
        assert_eq!(waiting_line(0), None, "none, no line");
        assert_eq!(
            waiting_line(1).unwrap_or_default(),
            "1 capture waits here, sealed. Unlock to file it in the Inbox."
        );
        assert_eq!(
            waiting_line(3).unwrap_or_default(),
            "3 captures wait here, sealed. Unlock to file them in the Inbox."
        );
    }

    #[test]
    fn unreadable_captures_are_said_calmly() {
        assert_eq!(unreadable_line(0), None, "all opened");
        assert_eq!(
            unreadable_line(1).unwrap_or_default(),
            "1 sealed capture could not be opened and is kept on this device."
        );
        assert_eq!(
            unreadable_line(2).unwrap_or_default(),
            "2 sealed captures could not be opened and are kept on this device."
        );
    }
}
