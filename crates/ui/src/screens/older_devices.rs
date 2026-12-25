//! The older-devices question, asked before a first picture, pin or imported pin.
//!
//! It names the devices, says what an older version does with pictures and pins, and goes on
//! only when the writer confirms. Other screens reuse it with their own confirm label.

mod words;

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    IntoView, RwSignal, Set, Signal, TextProp, component, view,
};
use wa_api::OldDevice;

use crate::components::{Button, ButtonStyle, Dialog};

pub use words::device_line;

/// The older-devices question. Lists `devices`; "Cancel" and Escape only close it. `confirm`
/// is the button that goes on anyway, and `on_confirm` runs when it is pressed (the dialog
/// closes first).
#[component]
pub fn OlderDevicesDialog(
    /// Shown while true; closing sets it back to false.
    open: RwSignal<bool>,
    /// The devices that would refuse, as the refusal named them.
    #[prop(into)]
    devices: Signal<Vec<OldDevice>>,
    /// The label of the button that goes on, e.g. "Import anyway".
    #[prop(into)]
    confirm: TextProp,
    /// Runs when the writer goes on.
    on_confirm: Callback<()>,
) -> impl IntoView {
    let go = move |_| {
        open.set(false);
        on_confirm.run(());
    };
    let rows = move || {
        devices
            .get()
            .iter()
            .map(|device| view! { <li>{device_line(device)}</li> })
            .collect_view()
    };
    view! {
        <Dialog open=open headline="Older devices" icon="folder">
            <ul class="wa-older__devices" aria-label="Older devices">{rows}</ul>
            <p class="wa-dialog__body">{words::EXPLANATION}</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=go>{move || confirm.get()}</Button>
            </div>
        </Dialog>
    }
}

/// Example devices for `?backup=older` in the demo: one with a build, one without.
pub fn preview_devices() -> Vec<OldDevice> {
    vec![
        OldDevice {
            name: "Old tablet".to_owned(),
            build: Some("0.6.1".to_owned()),
        },
        OldDevice {
            name: "Laptop".to_owned(),
            build: None,
        },
    ]
}
