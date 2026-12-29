//! The root: state, theme and platform glue, the router, the session guard, the snackbar.

use leptos::prelude::{
    Effect, Get, GetUntracked, IntoView, Memo, RwSignal, Set, With, component, provide_context,
    view,
};
use leptos_router::components::{ParentRoute, Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::{NavigateOptions, path};
use wa_api::SessionState;

use crate::components::Snackbars;
use crate::layout::AppShell;
use crate::screens::NotFound;
use crate::screens::binder::BinderScreen;
use crate::screens::board::{Corkboard, draft};
use crate::screens::capture::CaptureScreen;
use crate::screens::compare::CompareScreen;
use crate::screens::continuity::{self, ContinuityScreen};
use crate::screens::cuts::{CutsScreen, news::JarNews, read::CutScreen};
use crate::screens::desk::Desk;
use crate::screens::desk::sync::SyncScreen;
use crate::screens::gallery::Gallery;
use crate::screens::graph::{self, GraphScreen};
use crate::screens::inbox::Inbox;
use crate::screens::interview::InterviewScreen;
use crate::screens::ledger::LedgerScreen;
use crate::screens::map::{self, MapScreen};
use crate::screens::marks::MarksScreen;
use crate::screens::page::{PageScreen, saver};
use crate::screens::read::ReadScreen;
use crate::screens::relations::RelationsScreen;
use crate::screens::replace::ReplaceScreen;
use crate::screens::search::Search;
use crate::screens::settings::SettingsScreen;
use crate::screens::settings::licenses::LicensesScreen;
use crate::screens::timeline::calendar::CalendarScreen;
use crate::screens::timeline::visual::VisualScreen;
use crate::screens::timeline::{self, TimelineScreen};
use crate::screens::trash::TrashScreen;
use crate::screens::trash::read::TrashPageScreen;
use crate::screens::unlock::Unlock;
use crate::screens::wiki::WikiScreen;
use crate::screens::wiki::names::{self, NameHarvest};
use crate::screens::wiki::table::WikiTableScreen;
use crate::shared::SharedText;
use crate::state::sealed::{self, unreadable_line};
use crate::state::{AppState, BackHook, Sprints, connecting, lock, use_app, use_dictionary};
use crate::{platform, start, theme};

/// The whole app.
#[component]
pub fn App() -> impl IntoView {
    let app = AppState::new(start::theme(&start::search()));
    provide_context(app);
    let on_back = BackHook::default();
    provide_context(on_back);
    platform::start(app, on_back);
    provide_shared_state(app);
    view! {
        <Router>
            <SessionGuard />
            <SharedText />
            <JarNews />
            <Routes fallback=|| view! { <NotFound /> }>
                <Route path=path!("/unlock") view=Unlock />
                <ParentRoute path=path!("") view=AppShell>
                    <Route path=path!("") view=Desk />
                    <Route path=path!("binder") view=BinderScreen />
                    <Route path=path!("board") view=Corkboard />
                    <Route path=path!("wiki") view=WikiScreen />
                    <Route path=path!("wiki/names") view=NameHarvest />
                    <Route path=path!("wiki/table") view=WikiTableScreen />
                    <Route path=path!("page/:id") view=PageScreen />
                    <Route path=path!("page/:id/interview") view=InterviewScreen />
                    <Route path=path!("page/:id/compare/:snapshot") view=CompareScreen />
                    <Route path=path!("relationships") view=RelationsScreen />
                    <Route path=path!("graph") view=GraphScreen />
                    <Route path=path!("map/:id") view=MapScreen />
                    <Route path=path!("search") view=Search />
                    <Route path=path!("replace") view=ReplaceScreen />
                    <Route path=path!("inbox") view=Inbox />
                    <Route path=path!("trash") view=TrashScreen />
                    <Route path=path!("trash/cuts") view=CutsScreen />
                    <Route path=path!("trash/cuts/:id") view=CutScreen />
                    <Route path=path!("trash/:id") view=TrashPageScreen />
                    <Route path=path!("read") view=ReadScreen />
                    <Route path=path!("marks") view=MarksScreen />
                    <Route path=path!("ledger") view=LedgerScreen />
                    <Route path=path!("capture") view=CaptureScreen />
                    <Route path=path!("settings") view=SettingsScreen />
                    <Route path=path!("settings/licenses") view=LicensesScreen />
                    <Route path=path!("sync") view=SyncScreen />
                    <Route path=path!("timeline") view=TimelineScreen />
                    <Route path=path!("continuity") view=ContinuityScreen />
                    <Route path=path!("timeline/calendar") view=CalendarScreen />
                    <Route path=path!("timeline/visual") view=VisualScreen />
                    <Route path=path!("gallery") view=Gallery />
                </ParentRoute>
            </Routes>
            <Snackbars />
        </Router>
    }
}

/// Asks for the session and the settings, provides the linking, the connecting, the writing sprint, the held
/// count and the sealed counts, and keeps those in step with the session (ADR 0030, 0024).
fn provide_shared_state(app: AppState) {
    let _dictionary = use_dictionary();
    theme::follow(app);
    connecting::provide(app);
    app.refresh_session();
    app.load_settings();
    let sprint = Sprints::default();
    provide_context(sprint);
    sprint.preview(app);
    crate::shared::provide_held();
    sealed::provide();
    let sealing = sealed::use_sealing();
    let state = Memo::new(move |_| app.session.with(|s| s.as_ref().map(|s| s.state)));
    Effect::new(move |_| {
        if state.get().is_some() {
            sealed::refresh(app, sealing);
        }
    });
}

/// Sends the writer to `/unlock` whenever the vault is not open, remembering where they were;
/// once it opens again, sends the saves that waited for it.
#[component]
fn SessionGuard() -> impl IntoView {
    let app = use_app();
    let sealing = sealed::use_sealing();
    let navigate = use_navigate();
    let location = use_location();
    Effect::new(move |was: Option<bool>| {
        let unlocked = app.unlocked();
        if unlocked && was == Some(false) {
            saver::retry(app);
            draft::retry(app);
            sealed::refresh_then(app, sealing, move |counts| {
                if let Some(line) = unreadable_line(counts.unreadable) {
                    app.toasts.show(line);
                }
            });
        }
        if !unlocked {
            lock::over();
            names::forget();
            continuity::forget();
            graph::memory::forget();
            map::memory::forget();
            timeline::memory::forget();
        }
        unlocked
    });
    Effect::new(move |_| {
        let asked = app.session.with(|status| {
            let open = status
                .as_ref()
                .filter(|s| s.state == SessionState::Unlocked)?;
            let by = open.lock_asked_by.clone()?;
            Some((by, open.lock_for_passphrase))
        });
        if let Some((by, for_passphrase)) = asked {
            app.toasts.show(lock_asked_text(&by, for_passphrase));
            app.lock_now();
        }
    });
    let told = RwSignal::new(None);
    Effect::new(move |_| {
        let rekeyed = app.session.with(|status| {
            let open = status
                .as_ref()
                .filter(|s| s.state == SessionState::Unlocked)?;
            open.rekeyed
        });
        if rekeyed.is_some() && rekeyed != told.get_untracked() {
            told.set(rekeyed);
            app.toasts.show(REKEYED.to_owned());
        }
    });
    Effect::new(move |was: Option<Option<SessionState>>| {
        let state = app.session.with(|s| s.as_ref().map(|s| s.state))?;
        let path = location.pathname.get();
        if state != SessionState::Unlocked && path != "/unlock" {
            app.return_to
                .set(back_to(path, was == Some(Some(SessionState::Unlocked))));
            navigate(
                "/unlock",
                NavigateOptions {
                    replace: true,
                    ..NavigateOptions::default()
                },
            );
        }
        Some(state)
    });
}

/// Where an unlock leads back to, from `path`. A lock that found the writer on the capture
/// screen kept the text, so that screen is done; reached while locked (the "New capture"
/// shortcut) it still waits, on the lock screen's own capture step.
fn back_to(path: String, was_open: bool) -> Option<String> {
    Some(path).filter(|path| !(was_open && path == "/capture"))
}

/// What the writer reads, once, while a re-key on another device waits to be followed.
const REKEYED: &str = "This vault was re-keyed on another device. Sync waits: lock, then \
     unlock with the new passphrase. What you write here comes along";

/// What the writer reads when another device asked this one to lock, and why it did.
fn lock_asked_text(by: &str, for_passphrase: bool) -> String {
    let by = Some(by.trim()).filter(|name| !name.is_empty());
    let by = by.unwrap_or("Another device");
    if for_passphrase {
        format!(
            "{by} asked this device to lock because the passphrase is being changed. Your text \
             was saved. Next time you may need the new passphrase"
        )
    } else {
        format!("{by} asked this device to lock: your text was saved")
    }
}

#[cfg(test)]
mod tests {
    use super::{back_to, lock_asked_text};

    #[test]
    fn a_lock_request_says_who_asked_and_why() {
        assert_eq!(
            lock_asked_text("Laptop", false),
            "Laptop asked this device to lock: your text was saved"
        );
        let why = lock_asked_text(" ", true);
        assert!(why.starts_with("Another device asked"), "{why}");
        assert!(why.contains("the passphrase is being changed"), "{why}");
        assert!(why.ends_with("the new passphrase"), "{why}");
    }

    #[test]
    fn a_lock_leads_back_to_the_screen_but_not_to_a_capture_already_kept() {
        let back = |path: &str, was_open| back_to(path.to_owned(), was_open);
        assert_eq!(back("/inbox", true).as_deref(), Some("/inbox"));
        assert_eq!(back("/capture", true), None, "its text is in the Inbox");
        let shortcut = back("/capture", false);
        assert_eq!(shortcut.as_deref(), Some("/capture"), "it still waits");
    }
}
