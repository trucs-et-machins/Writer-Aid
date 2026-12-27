//! Damaged sealed captures (WB-75): a note in the Inbox while there are any, and the question
//! before they are removed for good. `/inbox?sealed=unreadable` shows it in the demo.

use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, ElementChild, Get, GetUntracked, IntoView,
    RwSignal, Set, Show, component, view,
};
use leptos::task::spawn_local;
use wa_api::DiscardDamaged;

use super::super::search::kit::count;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::sealed::use_sealing;
use crate::state::use_app;

/// The note and its dialog. `on_done` runs after a removal.
#[component]
pub fn DamagedCaptures(
    /// Runs after a removal, which may also have filed a capture that opened after all.
    #[prop(into)]
    on_done: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let sealing = use_sealing();
    let asking = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let damaged = move || sealing.0.get().damaged;
    let any = move || damaged() > 0;
    let remove = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match app.call(&DiscardDamaged).await {
                Ok(counts) => {
                    sealing.0.set(counts);
                    app.toasts.show(outcome(counts.damaged));
                    on_done.run(());
                },
                Err(error) => app.toasts.error(&error),
            }
            busy.set(false);
            asking.set(false);
        });
    };
    view! {
        <Show when=any>
            <div class="wa-inbox__item">
                <p class="wa-inbox__note">{move || note(damaged())}</p>
                <div class="wa-inbox__actions">
                    <Button variant=ButtonStyle::Text icon="delete" on:click=move |_| asking.set(true)>"Remove…"</Button>
                </div>
            </div>
        </Show>
        <Dialog open=asking headline="Remove for good?" icon="delete">
            <p class="wa-dialog__body">{move || question(damaged())}</p>
            <p class="wa-dialog__body">"This cannot be undone. Keeping a damaged capture does no harm: it takes a little space, and the app tries it again at each unlock."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| asking.set(false)>"Keep"</Button>
                <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=remove>"Remove for good"</Button>
            </div>
        </Dialog>
    }
}

/// "2 captures".
fn captures(damaged: u32) -> String {
    let damaged = usize::try_from(damaged).unwrap_or(usize::MAX);
    count(damaged, "capture", "captures")
}

/// What the note says about `damaged` captures.
fn note(damaged: u32) -> String {
    let (are, them) = if damaged == 1 {
        ("is", "It is")
    } else {
        ("are", "They are")
    };
    format!(
        "{} saved while the app was locked {are} damaged and cannot be opened. {them} kept on this device.",
        captures(damaged)
    )
}

/// What the dialog says is lost.
fn question(damaged: u32) -> String {
    format!(
        "The app cannot read what is in {}. Any text still in there is lost once removed.",
        captures(damaged)
    )
}

/// What the writer reads afterwards, with `left` damaged captures still here.
const fn outcome(left: u32) -> &'static str {
    if left == 0 {
        "Damaged captures removed."
    } else {
        "Some damaged captures could not be removed."
    }
}

#[cfg(test)]
mod tests {
    use super::{note, outcome, question};

    #[test]
    fn the_words_follow_the_count() {
        assert_eq!(
            note(1),
            "1 capture saved while the app was locked is damaged and cannot be opened. It is kept on this device."
        );
        assert!(note(2).starts_with("2 captures saved"));
        assert!(note(2).ends_with("They are kept on this device."));
        assert!(question(2).contains("in 2 captures."));
        assert_eq!(outcome(0), "Damaged captures removed.");
        assert!(outcome(1).starts_with("Some"));
    }
}
