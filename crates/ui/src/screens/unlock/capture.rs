//! The capture step of the lock screen: an idea typed while locked and sealed at once
//! (ADR 0030). Once the vault is open, what is still typed is filed by [`seal`].

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, OnAttribute, RwSignal, Set, Show, Signal, With, WithUntracked,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, SealCapture, SessionState};

use super::flow::Flow;
use super::title::StepTitle;
use crate::components::{Button, FieldKind, TextField};
use crate::platform::focus;
use crate::state::sealed::{self, Sealing};
use crate::state::{AppState, use_app};

/// What the capture step holds. It lives in the screen's flow, so Back keeps it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Draft {
    /// The typed text, kept until it is sealed.
    pub text: RwSignal<String>,
    /// A seal call is running.
    pub busy: RwSignal<bool>,
    /// The result of the last attempt, if it is still worth showing.
    pub note: RwSignal<Option<Note>>,
}

impl Draft {
    /// Whether the last attempt failed and the text has not changed since (untracked).
    pub fn failed(self) -> bool {
        self.note
            .with_untracked(|note| matches!(note, Some(Note::Failed(_))))
    }
}

/// What the writer reads after a seal attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// Sealed; it waits for the unlock.
    Sealed,
    /// Not sealed; the text is still here.
    Failed(String),
}

/// The capture step.
#[component]
pub fn CaptureStep(
    /// The screen's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let sealing = sealed::use_sealing();
    let draft = flow.draft;
    clear_note_when_typing(draft);
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        seal(app, sealing, draft);
    };
    let failed = move || match draft.note.get() {
        Some(Note::Failed(text)) => Some(text),
        _ => None,
    };
    let sealed = move || draft.note.with(|note| *note == Some(Note::Sealed));
    view! {
        <form class="wa-unlock__step" on:submit=submit aria-labelledby="wa-capture-title">
            <StepTitle flow=flow id="wa-capture-title" title="Capture an idea" />
            <p class="wa-unlock__text">"Encrypted on this device at once. It can be read only after you unlock."</p>
            <TextField
                label="An idea, a line, a name"
                value=draft.text
                kind=FieldKind::Multiline
                autocomplete="off"
                support=Signal::derive(failed)
                error=Signal::derive(move || draft.note.with(|note| matches!(note, Some(Note::Failed(_)))))
            />
            <Show when=sealed>
                <p class="wa-unlock__text" role="status">
                    "Sealed. It waits here until you unlock. Capture another, or go back."
                </p>
            </Show>
            <div class="wa-unlock__actions">
                <Button submit=true icon="lock" attr:disabled=move || draft.busy.get()>
                    {move || if draft.busy.get() { "Sealing…" } else { "Seal it" }}
                </Button>
            </div>
        </form>
    }
}

/// Drops the last note once the writer types again. Only non-empty text counts, so the empty
/// field left by a successful seal keeps its "Sealed" note, and opening the step keeps an error.
fn clear_note_when_typing(draft: Draft) {
    Effect::new(move |first: Option<()>| {
        let typed = draft.text.with(|text| !text.is_empty());
        if first.is_some() && typed {
            draft.note.set(None);
        }
    });
}

/// Seals the typed text, or files it when the vault is open.
/// Nothing is sent for blank text; the text stays on any failure.
pub fn seal(app: AppState, sealing: Sealing, draft: Draft) {
    if draft.busy.get_untracked() {
        return;
    }
    let text = draft.text.get_untracked();
    if text.trim().is_empty() {
        draft
            .note
            .set(Some(Note::Failed("Write something first.".to_owned())));
        focus::first_invalid();
        return;
    }
    draft.busy.set(true);
    draft.note.set(None);
    spawn_local(async move {
        match app.call(&SealCapture { text: text.clone() }).await {
            Ok(counts) => {
                if draft.text.with_untracked(|now| *now == text) {
                    draft.text.set(String::new());
                }
                sealing.0.set(counts);
                if app.session_state() == Some(SessionState::Unlocked) {
                    app.toasts.show(filed_line(counts.waiting));
                    app.refresh_inbox();
                } else {
                    draft.note.set(Some(Note::Sealed));
                }
                draft.busy.set(false);
            },
            Err(error) => {
                draft.note.set(Some(Note::Failed(seal_error(&error))));
                draft.busy.set(false);
                focus::first_invalid();
            },
        }
    });
}

/// The words for a capture taken while the vault is open. One still waits only when another
/// device's new passphrase won over this device's own (ADR 0030).
const fn filed_line(waiting: u32) -> &'static str {
    if waiting == 0 {
        "Added to the Inbox."
    } else {
        "Sealed. It is added to the Inbox once you unlock with the new passphrase."
    }
}

/// The words for a capture that was not sealed. The text itself is never shown back.
fn seal_error(error: &ApiError) -> String {
    if let ApiError::Invalid(why) = error
        && !why.is_empty()
    {
        return why.clone();
    }
    if matches!(error, ApiError::Locked) {
        return "Unlock the vault once on this device first, so captures can be sealed.".to_owned();
    }
    crate::state::toasts::error_text(error)
}

#[cfg(test)]
mod tests {
    use wa_api::ApiError;

    use super::{filed_line, seal_error};

    #[test]
    fn a_capture_that_still_waits_is_not_called_added() {
        assert_eq!(filed_line(0), "Added to the Inbox.");
        assert!(filed_line(1).starts_with("Sealed."));
    }

    #[test]
    fn a_refused_capture_says_why_without_the_text() {
        assert_eq!(
            seal_error(&ApiError::Invalid("500 captures already wait".to_owned())),
            "500 captures already wait"
        );
        assert!(seal_error(&ApiError::Locked).contains("Unlock"));
        assert_ne!(seal_error(&ApiError::Storage("disk".to_owned())), "");
    }
}
