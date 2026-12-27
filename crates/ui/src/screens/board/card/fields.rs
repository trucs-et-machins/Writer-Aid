//! The title and synopsis of a card as fields, saved as they are typed.

use core::time::Duration;

use leptos::ev::{FocusEvent, KeyboardEvent};
use leptos::html;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GetValue, IntoView,
    Memo, NodeRef, NodeRefAttribute, OnAttribute, PropAttribute, RwSignal, Set, SetValue,
    StoredValue, TimeoutHandle, UpdateValue, WithUntracked, component, event_target_value,
    on_cleanup, set_timeout_with_handle, view,
};
use leptos::task::spawn_local;
use wa_domain::PageId;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{HtmlElement, HtmlTextAreaElement, Node};

use super::super::draft::{self, Words};
use super::super::state::BoardState;
use crate::components::{Button, ButtonStyle};
use crate::platform::focus;
use crate::screens::binder::tree::Row;
use crate::state::AppState;

/// How long typing pauses before it is saved.
const PAUSE: Duration = Duration::from_millis(700);

/// What is typed on one card. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
struct Typing {
    app: StoredValue<AppState>,
    editing: RwSignal<Option<PageId>>,
    id: PageId,
    title: RwSignal<String>,
    synopsis: RwSignal<String>,
    timer: StoredValue<Option<TimeoutHandle>>,
}

impl Typing {
    /// Forgets the save that waits for a pause.
    fn stop(self) {
        if let Some(waiting) = self.timer.try_update_value(Option::take).flatten() {
            waiting.clear();
        }
    }

    /// Notes what the fields say, saved after a pause.
    fn typed(self) {
        let now = Words {
            title: self.title.get_untracked(),
            synopsis: self.synopsis.get_untracked(),
        };
        draft::change(self.id, now);
        self.stop();
        let app = self.app.get_value();
        let timer = set_timeout_with_handle(move || draft::retry(app), PAUSE).ok();
        self.timer.set_value(timer);
    }

    /// Closes the fields, which saves them, and goes back to the card.
    fn done(self) {
        self.editing.set(None);
        let id = self.id;
        focus::later(format!("[data-card=\"{id}\"] .wa-board-card__synopsis"));
    }

    /// Ctrl+Enter and Escape finish.
    fn keys(self, event: &KeyboardEvent) {
        let sends = event.key() == "Enter" && (event.ctrl_key() || event.meta_key());
        if sends || event.key() == "Escape" {
            event.prevent_default();
            event.stop_propagation();
            self.done();
        }
    }

    /// Closes the fields when the focus goes elsewhere in the app.
    fn left(self, event: &FocusEvent, form: Option<&Node>) {
        let to = event.related_target();
        let Some(to) = to.and_then(|it| it.dyn_into::<Node>().ok()) else {
            return;
        };
        let inside = form.is_some_and(|form| form.contains(Some(&to)));
        if !inside && self.editing.try_get_untracked() == Some(Some(self.id)) {
            self.editing.set(None);
        }
    }
}

/// The card while its title and synopsis are typed: saved after a pause and when it closes.
#[component]
pub fn Fields(
    /// The board.
    board: BoardState,
    /// The page.
    id: PageId,
    /// Its row, for what the card showed.
    row: Memo<Option<Row>>,
) -> impl IntoView {
    let shown = row.with_untracked(|row| {
        row.as_ref().map(|row| Words {
            title: row.page.title.clone(),
            synopsis: row.page.synopsis.clone(),
        })
    });
    let start = draft::open(id, &shown.unwrap_or_default());
    let untitled = start.title.trim().is_empty();
    let typing = Typing {
        app: board.shared,
        editing: board.editing,
        id,
        title: RwSignal::new(start.title),
        synopsis: RwSignal::new(start.synopsis),
        timer: StoredValue::new(None),
    };
    let app = board.app();
    on_cleanup(move || {
        typing.stop();
        draft::close(app, id);
    });
    let node = NodeRef::<html::Form>::new();
    first_field(node, untitled);
    view! {
        <form class="wa-board-card__form" node_ref=node
            on:focusout=move |event| typing.left(&event, node.try_get_untracked().flatten().as_deref().map(AsRef::as_ref))
            on:keydown=move |event| typing.keys(&event)
            on:submit=move |event| { event.prevent_default(); typing.done(); }>
            <input class="wa-board-card__input wa-board-card__input--title" type="text" aria-label="Title" placeholder="Title"
                prop:value=move || typing.title.get()
                on:input=move |event| { typing.title.set(event_target_value(&event)); typing.typed(); } />
            <textarea class="wa-board-card__input" aria-label="Synopsis" rows="5" placeholder="What happens here?"
                prop:value=move || typing.synopsis.get()
                on:input=move |event| { typing.synopsis.set(event_target_value(&event)); typing.typed(); }></textarea>
            <Button variant=ButtonStyle::Text submit=true>"Done"</Button>
        </form>
    }
}

/// Focuses the title of a card without one, else the end of the synopsis.
fn first_field(node: NodeRef<html::Form>, untitled: bool) {
    Effect::new(move |_| {
        let Some(form) = node.get() else { return };
        spawn_local(async move {
            let selector = if untitled { "input" } else { "textarea" };
            let Some(field) = form.query_selector(selector).ok().flatten() else {
                return;
            };
            if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
                let end = u32::try_from(area.value().encode_utf16().count()).unwrap_or(u32::MAX);
                let _placed: Result<(), JsValue> = area.set_selection_range(end, end);
            }
            if let Some(field) = field.dyn_ref::<HtmlElement>() {
                let _focused: Result<(), JsValue> = field.focus();
            }
        });
    });
}
