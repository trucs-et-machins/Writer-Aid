//! The unlock screen (`/unlock`), outside the shell.
//!
//! No vault: a welcome, then creating one (passphrase, then the 24 recovery words) or
//! joining the one of another device (any sync place). A join keeps its own screen
//! until the vault has arrived. Locked: the passphrase, or the recovery words
//! with a new passphrase. Once the vault is open it returns to where the writer was.

pub mod back;
pub mod capture;
pub mod create;
pub mod finish;
pub mod flow;
pub mod join;
pub mod link_again;
pub mod locked;
pub mod recover;
pub mod rules;
pub mod title;
pub mod welcome;
pub mod words;

use std::rc::Rc;

use leptos::prelude::{
    AnyView, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, Set,
    SetValue, Show, Track, With, component, on_cleanup, use_context, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{RemoteKind, SessionState};

use self::flow::{Flow, Part, Step, opens_capture, part};
use crate::backend;
use crate::components::Icon;
use crate::platform::focus;
use crate::state::sealed;
use crate::state::{AppState, BackHook, use_app, use_connecting, use_linking};

/// The unlock screen.
#[component]
pub fn Unlock() -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let connecting = use_connecting();
    let flow = Flow::default();
    let step = flow.step;
    show_preview(flow);
    follow_session(app, flow);
    if let Some(BackHook(on_back)) = use_context::<BackHook>() {
        on_back.set_value(Some(Rc::new(move || {
            flow.go_back(app, linking, connecting)
        })));
        on_cleanup(move || on_back.set_value(None));
    }
    let shown = Memo::new(move |_| {
        let state = app.session.with(|s| s.as_ref().map(|s| s.state));
        let joining = app
            .sync
            .with(|s| s.as_ref().is_some_and(|s| s.remote != RemoteKind::None));
        part(step.get(), state, joining)
    });
    Effect::new(move |before: Option<()>| {
        shown.track();
        if before.is_some() {
            focus::step_title();
        }
    });
    let compact = move || !matches!(shown.get(), Part::Welcome | Part::Locked | Part::Nothing);
    let synthetic = move || {
        app.session
            .with(|s| s.as_ref().is_some_and(|s| s.synthetic))
    };
    view! {
        <main class="wa-unlock" class:wa-unlock--compact=compact>
            <div class="wa-unlock__panel">
                <Brand />
                {move || show(shown.get(), flow)}
                <Show when=synthetic>
                    <p class="wa-unlock__demo">"Synthetic demo vault"</p>
                </Show>
            </div>
        </main>
    }
}

/// The view of `part`.
fn show(part: Part, flow: Flow) -> AnyView {
    match part {
        Part::Welcome => view! { <welcome::Welcome step=flow.step /> }.into_any(),
        Part::Create => view! { <create::Create flow=flow /> }.into_any(),
        Part::Words => view! { <words::Words flow=flow /> }.into_any(),
        Part::Join => view! { <join::Join flow=flow /> }.into_any(),
        Part::Finish => view! { <finish::FinishJoin flow=flow /> }.into_any(),
        Part::Locked => view! { <locked::Locked flow=flow /> }.into_any(),
        Part::Recover => view! { <recover::Recover flow=flow /> }.into_any(),
        Part::Capture => view! { <capture::CaptureStep flow=flow /> }.into_any(),
        Part::Nothing => ().into_any(),
    }
}

/// Starts where the demo's `?join=` asks.
fn show_preview(flow: Flow) {
    match backend::preview().as_deref() {
        Some("form" | "empty" | "code") => flow.step.set(Step::Join),
        Some("found") => flow.joined.set(true),
        Some(_) | None => {},
    }
}

/// The name, the mark and the promise.
#[component]
fn Brand() -> impl IntoView {
    view! {
        <header class="wa-unlock__brand">
            <span class="wa-unlock__mark">
                <Icon name="edit_note" />
            </span>
            <h1 class="wa-unlock__name">"Writer Aid"</h1>
            <p class="wa-unlock__promise">"Your words, encrypted, on your devices."</p>
        </header>
    }
}

/// The effects that follow the session: leaving once open, arrivals, and the shortcut.
fn follow_session(app: AppState, flow: Flow) {
    leave_when_open(app, flow);
    greet_arrival(app, flow);
    open_capture_when_ready(app, flow);
}

/// Leaves for where the writer was once the vault is open, except while a new vault is made:
/// its words must be seen first, and the backend may announce the open vault before the
/// create call returns them. Text typed on the capture step is filed first (the vault is open,
/// so it goes to the Inbox at once); if that fails the capture step shows the text and the
/// error, until it is filed or cleared.
fn leave_when_open(app: AppState, flow: Flow) {
    let navigate = use_navigate();
    let sealing = sealed::use_sealing();
    let draft = flow.draft;
    let blank = Memo::new(move |_| draft.text.with(|text| text.trim().is_empty()));
    Effect::new(move |was: Option<bool>| {
        let ready = app.unlocked() && flow.step.get().may_leave();
        let (busy, blank) = (draft.busy.get(), blank.get());
        if !ready || busy {
            return ready;
        }
        if !blank {
            if was != Some(true) || !draft.failed() {
                capture::seal(app, sealing, draft);
            } else if flow.step.get_untracked() != Step::Capture {
                flow.step.set(Step::Capture);
            }
            return true;
        }
        let target = app
            .return_to
            .get_untracked()
            .unwrap_or_else(|| "/".to_owned());
        app.return_to.set(None);
        navigate(
            &target,
            NavigateOptions {
                replace: true,
                ..NavigateOptions::default()
            },
        );
        true
    });
}

/// The "New capture" shortcut on a locked device that can seal: opens the capture step here,
/// and clears the way back to `/capture`, so a later unlock does not land on an empty screen.
fn open_capture_when_ready(app: AppState, flow: Flow) {
    let sealing = sealed::use_sealing();
    Effect::new(move |_| {
        let locked = app
            .session
            .with(|s| s.as_ref().is_some_and(|s| s.state == SessionState::Locked));
        let asked = app.return_to.with(|to| to.as_deref() == Some("/capture"));
        let sealing_now = locked && sealed::ready(sealing) && asked;
        if opens_capture(flow.step.get_untracked(), sealing_now) {
            app.return_to.set(None);
            flow.step.set(Step::Capture);
        }
    });
}

/// When a vault arrives on a device without one, goes to the passphrase and says so. Never
/// from a vault being made here: its words come first.
fn greet_arrival(app: AppState, flow: Flow) {
    Effect::new(move |before: Option<Option<SessionState>>| {
        let now = app.session.with(|s| s.as_ref().map(|s| s.state));
        let arrived =
            before.flatten() == Some(SessionState::NoVault) && now == Some(SessionState::Locked);
        if arrived && flow.step.get_untracked().may_leave() {
            flow.joined.set(true);
            flow.step.set(Step::Start);
        }
        now
    });
}
