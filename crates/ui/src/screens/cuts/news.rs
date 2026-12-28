//! What a save says about the jar: the first cut ever kept on this device is announced once,
//! a jar that cannot be written once per unlock; everything else is silent.

use std::cell::Cell;

use leptos::prelude::{ArcRwSignal, Callback, Effect, Get, GetUntracked, IntoView, Set, component};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{CutNews, GetSettings, Settings};

use super::{HREF, putback};
use crate::state::{AppState, use_app};

/// The first cut kept on this device.
const KEPT: &str = "That long cut is kept for a while.";
/// The jar could not be written.
const FAILED: &str = "A long cut could not be kept: the page itself is saved.";

thread_local! {
    /// The writer heard of a failure since the vault opened.
    static FAILURE_TOLD: Cell<bool> = const { Cell::new(false) };
    /// The first cut is being announced.
    static TELLING: Cell<bool> = const { Cell::new(false) };
    /// An address to go to, asked for outside any screen.
    static WAY: ArcRwSignal<Option<String>> = ArcRwSignal::new(None);
}

/// What to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Say {
    /// Nothing.
    Nothing,
    /// The first cut ever.
    First,
    /// A cut was lost.
    Failure,
}

/// What the writer heard of already.
#[derive(Clone, Copy, Debug)]
struct Known {
    /// The jar.
    jar: bool,
    /// A failure since the vault opened.
    failure: bool,
}

/// Decides from the news and what is known already.
const fn say(news: Option<CutNews>, known: Known) -> Say {
    match news {
        Some(CutNews::Kept) if !known.jar => Say::First,
        Some(CutNews::Failed) if !known.failure => Say::Failure,
        _ => Say::Nothing,
    }
}

/// Takes in what a save said about the jar.
pub fn heard(app: AppState, news: Option<CutNews>) {
    let known = Known {
        jar: TELLING.get() || app.settings.get_untracked().cuts.told,
        failure: FAILURE_TOLD.get(),
    };
    match say(news, known) {
        Say::Nothing => {},
        Say::First => announce(app),
        Say::Failure => {
            FAILURE_TOLD.set(true);
            app.toasts.show(FAILED);
        },
    }
}

/// Announces the jar, unless this device's stored settings say it was; then stores that.
fn announce(app: AppState) {
    TELLING.set(true);
    let before = app.settings.get_untracked();
    spawn_local(async move {
        if let Ok(stored) = app.call(&GetSettings).await {
            let told = stored.cuts.told;
            let current = newest(&before, app.settings.get_untracked(), stored);
            app.settings.set(current);
            if !told {
                app.edit_settings(|settings| settings.cuts.told = true);
                let show = Callback::new(|()| lead_to(HREF.to_owned()));
                app.toasts.with_action(KEPT, "Show", show);
            }
        }
        TELLING.set(false);
    });
}

/// The settings to go on from: what the writer changed while `stored` was on its way wins.
fn newest(before: &Settings, now: Settings, stored: Settings) -> Settings {
    if *before == now { stored } else { now }
}

/// Goes to an address inside the app, from a message that outlives its screen.
pub fn lead_to(href: String) {
    WAY.with(|way| way.set(Some(href)));
}

/// Follows [`lead_to`], and forgets what a lock ends; renders nothing. Must sit inside the
/// router.
#[component]
pub fn JarNews() -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    Effect::new(move |_| {
        if !app.unlocked() {
            FAILURE_TOLD.set(false);
            putback::forget();
        }
    });
    Effect::new(move |_| {
        if let Some(href) = WAY.with(Get::get) {
            WAY.with(|way| way.set(None));
            navigate(&href, NavigateOptions::default());
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{CutNews, Settings};

    use super::{Known, Say, newest, say};

    #[test]
    fn the_first_cut_and_the_first_failure_are_told_once() {
        let say = |news, jar, failure| say(news, Known { jar, failure });
        assert_eq!(say(None, false, false), Say::Nothing);
        assert_eq!(say(Some(CutNews::Kept), false, true), Say::First);
        assert_eq!(say(Some(CutNews::Kept), true, false), Say::Nothing);
        assert_eq!(say(Some(CutNews::Failed), true, false), Say::Failure);
        assert_eq!(say(Some(CutNews::Failed), false, true), Say::Nothing);
    }

    #[test]
    fn a_setting_changed_meanwhile_is_not_lost() {
        let old = Settings::default();
        let mut changed = old.clone();
        changed.editor.typewriter = !old.editor.typewriter;
        let kept = newest(&old, changed.clone(), old.clone());
        assert_eq!(kept, changed, "the writer's own change");
        let loaded = newest(&old, old.clone(), changed.clone());
        assert_eq!(loaded, changed, "settings not loaded yet");
    }
}
