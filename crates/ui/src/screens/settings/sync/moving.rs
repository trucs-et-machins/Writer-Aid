//! "Move to another place…": explains, syncs once more with the present place, says what
//! could not come along, and only then disconnects and shows the list of places.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GlobalAttributes, IntoAny,
    IntoView, RwSignal, Set, component, view,
};
use wa_api::{DisconnectRemote, MoveCheck, PrepareMove, RemoteKind};

use super::attempt::AttemptError;
use super::names;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::platform::focus;
use crate::state::attempt::Attempt;
use crate::state::connecting::button_id;
use crate::state::{AppState, Connecting, Linking, use_app, use_connecting, use_linking};

/// Whether everything of the present place is on this device.
pub const fn is_complete(check: &MoveCheck) -> bool {
    check.reached && check.left == 0
}

/// What could not come along from `place`; nothing if all did.
pub fn left_behind(check: &MoveCheck, place: RemoteKind) -> Option<String> {
    let name = names::in_words(place);
    if !check.reached {
        let name = names::capital(name);
        return Some(format!(
            "{name} could not be reached. What your other devices wrote may be only there, and not on this device."
        ));
    }
    match check.left {
        0 => None,
        1 => Some(format!(
            "1 file could not come along. Some of your writing may be only in {name}."
        )),
        many => Some(format!(
            "{many} files could not come along. Some of your writing may be only in {name}."
        )),
    }
}

/// The dialog's state. `wanted` is false once the writer closed it, so a late answer
/// never disconnects anything.
#[derive(Clone, Copy)]
struct Moving {
    place: RemoteKind,
    open: RwSignal<bool>,
    wanted: RwSignal<bool>,
    left: RwSignal<Option<String>>,
    attempt: Attempt,
    linking: Linking,
    connecting: Connecting,
}

/// The button and its dialog.
#[component]
pub fn MoveButton(
    /// The place this device syncs with.
    place: RemoteKind,
) -> impl IntoView {
    let app = use_app();
    let moving = Moving {
        place,
        open: RwSignal::new(false),
        wanted: RwSignal::new(false),
        left: RwSignal::new(None),
        attempt: Attempt::default(),
        linking: use_linking(),
        connecting: use_connecting(),
    };
    Effect::new(move |_| {
        if !moving.open.get() {
            moving.wanted.set(false);
            moving.left.set(None);
            moving.attempt.error.set(None);
        }
    });
    if let Some(shown) = crate::backend::preview_place().filter(|shown| shown.starts_with("move")) {
        moving.open.set(true);
        if shown != "move" {
            Effect::new(move |_| check(app, &moving));
        }
    }
    view! {
        <Button variant=ButtonStyle::Text on:click=move |_| moving.open.set(true)>
            "Move to another place…"
        </Button>
        <Dialog open=moving.open headline="Move to another place" icon="cloud_done">
            {move || match moving.left.get() {
                None => view! { <Explained place=place /> }.into_any(),
                Some(left) => view! { <Left left=left place=place /> }.into_any(),
            }}
            <AttemptError attempt=moving.attempt />
            <Actions moving=moving />
        </Dialog>
    }
}

/// Stop or go on, whatever the dialog says now.
#[component]
fn Actions(moving: Moving) -> impl IntoView {
    let app = use_app();
    let busy = moving.attempt.busy;
    let left = move || moving.left.get().is_some();
    let go = move |_| {
        if moving.left.get_untracked().is_some() {
            disconnect(app, &moving);
        } else {
            check(app, &moving);
        }
    };
    view! {
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| moving.open.set(false)>
                {move || if left() { "Stop here" } else { "Cancel" }}
            </Button>
            <Button variant=ButtonStyle::Text on:click=go attr:disabled=move || busy.get()>
                {move || match (busy.get(), left()) {
                    (true, _) => "Syncing once more…",
                    (false, true) => "Go on anyway",
                    (false, false) => "Choose the new place",
                }}
            </Button>
        </div>
    }
}

/// What moving means, in steps.
#[component]
fn Explained(place: RemoteKind) -> impl IntoView {
    let name = names::in_words(place);
    view! {
        <ol class="wa-steps">
            <li>"Wait until every device says "<strong>"Synced"</strong>"."</li>
            <li>"Here: choose the new place. This device fills it with the whole vault."</li>
            <li>"On each other device: choose the same new place."</li>
        </ol>
        <p class="wa-dialog__body">
            {format!("Nothing is deleted in {name}. Keep it until every device has moved.")}
        </p>
    }
}

/// What could not come along, and what the two ways on mean.
#[component]
fn Left(left: String, place: RemoteKind) -> impl IntoView {
    let name = names::in_words(place);
    view! {
        <p class="wa-dialog__body" role="alert"><strong>{left}</strong></p>
        <p class="wa-dialog__body">
            {format!("Better: stop here, let every device sync, then move. If you go on, nothing is deleted in {name}. Keep it, so you can connect it again.")}
        </p>
    }
}

/// Syncs once more; goes on by itself when everything came along.
fn check(app: AppState, moving: &Moving) {
    let moving = *moving;
    moving.wanted.set(true);
    moving.attempt.run(app, &PrepareMove, move |reply| {
        let wanted = moving.wanted.try_get_untracked().unwrap_or(false);
        let Ok(found) = reply else { return };
        if !wanted {
            return;
        }
        if is_complete(&found) {
            disconnect(app, &moving);
        } else {
            moving.left.set(left_behind(&found, moving.place));
            focus::later(".wa-dialog[open] .wa-dialog__actions .wa-btn".to_owned());
        }
    });
}

/// Disconnects the present place, then shows the list of places.
fn disconnect(app: AppState, moving: &Moving) {
    let moving = *moving;
    moving.attempt.run(app, &DisconnectRemote, move |reply| {
        if let Ok(status) = reply {
            moving.open.set(false);
            moving.linking.forget();
            moving.connecting.choice.set(None);
            moving.connecting.moved_from.set(Some(moving.place));
            app.sync.set(Some(status));
            focus::later(format!("#{}", button_id(RemoteKind::Nextcloud)));
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{MoveCheck, RemoteKind};

    use super::{is_complete, left_behind};

    #[test]
    fn only_a_whole_round_lets_the_move_go_on_by_itself() {
        let check = |reached, left| MoveCheck { reached, left };
        assert!(is_complete(&check(true, 0)), "all here");
        for part in [check(true, 1), check(false, 0), check(false, 4)] {
            assert!(!is_complete(&part), "{part:?}");
            assert!(left_behind(&part, RemoteKind::Koofr).is_some(), "{part:?}");
        }
        assert_eq!(left_behind(&check(true, 0), RemoteKind::Koofr), None);
    }

    #[test]
    fn it_says_what_stayed_and_where() {
        let say = |reached, left, place| left_behind(&MoveCheck { reached, left }, place).unwrap();
        let one = say(true, 1, RemoteKind::Dropbox);
        assert!(
            one.starts_with("1 file could") && one.contains("Dropbox"),
            "{one}"
        );
        let many = say(true, 3, RemoteKind::WebDav);
        assert!(many.starts_with("3 files"), "{many}");
        let away = say(false, 0, RemoteKind::Folder);
        assert!(
            away.starts_with("Your sync folder could not be reached"),
            "{away}"
        );
    }
}
