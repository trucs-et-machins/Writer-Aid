//! Android: asks the keyboard not to learn from the writing (WB-08), and says which keyboard is
//! in use and whether it came with the phone (WB-11). Only a line to read: nothing is blocked.

use leptos::ev;
use leptos::prelude::{
    Get, IntoView, RwSignal, Set, Signal, With, component, document, on_cleanup, view,
    window_event_listener,
};
use leptos::task::spawn_local;
use wa_api::{GetKeyboard, Keyboard, KeyboardLearning};
use web_sys::VisibilityState;

use super::row::{Row, SwitchRow};
use crate::platform;
use crate::state::{AppState, use_app};

/// Whether these rows show: on Android, and in the demo with `?keyboard=`.
pub fn shown() -> bool {
    platform::is_android()
        || cfg!(feature = "demo")
            && crate::start::pairs(&crate::start::search()).any(|(key, _value)| key == "keyboard")
}

/// The request not to learn, then the keyboard in use.
#[component]
pub fn KeyboardRows() -> impl IntoView {
    let app = use_app();
    let refused = move || {
        app.settings
            .with(|s| s.keyboard_learning == KeyboardLearning::Refused)
    };
    let choose = move |refuse: bool| {
        let learning = if refuse {
            KeyboardLearning::Refused
        } else {
            KeyboardLearning::Allowed
        };
        app.edit_settings(|s| s.keyboard_learning = learning);
    };
    let keyboard = RwSignal::new(None);
    refresh(app, keyboard);
    let back = window_event_listener(ev::visibilitychange, move |_| {
        if document().visibility_state() == VisibilityState::Visible {
            refresh(app, keyboard);
        }
    });
    on_cleanup(move || back.remove());
    view! {
        <SwitchRow
            title="Ask the keyboard not to learn from my writing"
            detail="Suggestions and autocorrect keep working. This is a request; some keyboards ignore it."
            checked=Signal::derive(refused)
            on_toggle=choose
        />
        {move || keyboard.get().map(|keyboard: Keyboard| {
            let title = format!("Your keyboard: {}", keyboard.name);
            view! { <Row title=title detail=origin(keyboard.built_in)>""</Row> }
        })}
    }
}

/// Reads the keyboard in use; the writer may have changed it in the phone's settings.
fn refresh(app: AppState, keyboard: RwSignal<Option<Keyboard>>) {
    spawn_local(async move {
        if let Ok(found) = app.call(&GetKeyboard).await {
            keyboard.set(found);
        }
    });
}

/// What it means that a keyboard came with the phone, or did not.
const fn origin(built_in: bool) -> &'static str {
    if built_in {
        "It came with the phone. It can still choose to ignore this request."
    } else {
        "It was installed later. It may ignore this request, or send what you type to its maker."
    }
}

#[cfg(test)]
mod tests {
    use super::origin;

    #[test]
    fn neither_kind_of_keyboard_is_called_safe() {
        for built_in in [true, false] {
            assert!(origin(built_in).contains("ignore this request"));
        }
        assert!(origin(false).contains("installed later"));
    }
}
