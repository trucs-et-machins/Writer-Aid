//! The dialog that lists the pictures and pins a removal would lose for good. "Keep the old
//! folder" is the default; removing needs the checkbox first.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    IntoView, OnAttribute, PropAttribute, RwSignal, Set, With, component, event_target_checked,
    view,
};
use wa_api::LostImage;

use super::words;
use crate::components::{Button, ButtonStyle, Dialog};

/// The lost list, the checkbox, and the two answers.
#[component]
pub fn LostDialog(
    /// Shown while true; "Keep the old folder" and Escape set it back to false.
    open: RwSignal<bool>,
    /// The images the refusal listed, in the order shown.
    images: RwSignal<Vec<LostImage>>,
    /// Whether the writer has ticked "I understand these are lost for good".
    understood: RwSignal<bool>,
    /// Runs with the ids shown, when the writer removes the old folder.
    on_remove: Callback<Vec<String>>,
) -> impl IntoView {
    let headline = move || {
        images.with(|list| {
            let (pictures, pins) = words::counts(list);
            words::lost_headline(pictures, pins)
        })
    };
    let rows = move || {
        images
            .with(|list| words::lost_lines(list))
            .into_iter()
            .map(|line| {
                view! {
                    <li class="wa-remove-old__row">
                        <span class="wa-remove-old__name">{line.title}</span>
                        {line.size.map(|size| view! { <span class="wa-remove-old__size">{size}</span> })}
                    </li>
                }
            })
            .collect_view()
    };
    let keep = move |_| open.set(false);
    let remove = move |_| {
        let ids: Vec<String> =
            images.with(|list| list.iter().map(|image| image.id.clone()).collect());
        on_remove.run(ids);
    };
    view! {
        <Dialog open=open headline=headline icon="delete">
            <p class="wa-dialog__body">"Removing the old folder loses these for good. Keeping the old folder costs only space, so keep it unless you are sure you do not need them."</p>
            <ul class="wa-remove-old__list" aria-label="Pictures and pins that would be lost">{rows}</ul>
            <label class="wa-check">
                <input
                    type="checkbox"
                    class="wa-check__box"
                    prop:checked=move || understood.get()
                    on:change=move |event| understood.set(event_target_checked(&event))
                />
                "I understand these are lost for good"
            </label>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || !understood.get() on:click=remove>"Remove the old folder"</Button>
                <Button variant=ButtonStyle::Filled attr:autofocus=true on:click=keep>"Keep the old folder"</Button>
            </div>
        </Dialog>
    }
}
