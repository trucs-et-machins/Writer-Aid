//! What the parts of the board share, and what they do to the binder: move and add cards.

use leptos::html;
use leptos::prelude::{
    Callback, GetUntracked, GetValue, Memo, NodeRef, RwSignal, Set, StoredValue, With,
    WithUntracked,
};
use leptos::task::spawn_local;
use wa_api::{CreatePage, MovePage};
use wa_domain::PageId;

use super::drag::Dragging;
use super::model::{self, Section};
use crate::platform::focus;
use crate::screens::binder::actions;
use crate::screens::binder::menu::RowMenu;
use crate::screens::binder::state::{reload, use_outline};
use crate::screens::binder::tree::Outline;
use crate::screens::page::changes;
use crate::state::AppState;

/// What the board's parts share. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
pub struct BoardState {
    /// The app; see [`BoardState::app`].
    pub shared: StoredValue<AppState>,
    /// The binder it shows.
    pub outline: RwSignal<Option<Outline>>,
    /// The sections, in reading order.
    pub sections: Memo<Vec<Section>>,
    /// The scrolling pane.
    pub body: NodeRef<html::Div>,
    /// The card being dragged.
    pub dragging: Dragging,
    /// The card whose title and synopsis are being typed.
    pub editing: RwSignal<Option<PageId>>,
    /// The open card menu.
    pub menu: RwSignal<Option<RowMenu>>,
    /// The last move, read out by screen readers.
    pub said: RwSignal<String>,
    /// A move is on its way.
    pub busy: RwSignal<bool>,
}

impl BoardState {
    /// The board of the open vault; owned by the calling component.
    pub fn new(app: AppState) -> Self {
        let outline = use_outline(app);
        let sections = Memo::new(move |_| {
            outline
                .with(|it| it.as_ref().map(model::sections))
                .unwrap_or_default()
        });
        Self {
            shared: StoredValue::new(app),
            outline,
            sections,
            body: NodeRef::new(),
            dragging: Dragging::new(),
            editing: RwSignal::new(None),
            menu: RwSignal::new(None),
            said: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
        }
    }

    /// The app.
    pub fn app(self) -> AppState {
        self.shared.get_value()
    }

    /// How far the board is scrolled.
    pub fn scroll_top(self) -> i32 {
        self.body
            .get_untracked()
            .map_or(0, |body| body.scroll_top())
    }

    /// Moves a card, shows it there at once and offers the way back. With `keys` the
    /// focus follows it.
    pub fn shift(self, call: MovePage, keys: bool) {
        if self.busy.get_untracked() {
            return;
        }
        let back = self.sections.with_untracked(|it| model::back(it, call.id));
        self.busy.set(true);
        let app = self.app();
        spawn_local(async move {
            match app.call(&call).await {
                Ok(()) => {
                    reload(app, self.outline).await;
                    self.moved(app, call.id, back, keys);
                    changes::bump();
                    app.refresh_sync();
                },
                Err(error) => app.toasts.error(&error),
            }
            let _gone = self.busy.try_set(false);
        });
    }

    /// Says where a card is now, with an Undo.
    fn moved(self, app: AppState, id: PageId, back: Option<MovePage>, keys: bool) {
        let place = self.sections.try_with_untracked(|it| model::place(it, id));
        let Some(place) = place.flatten() else {
            return;
        };
        let _gone = self.said.try_set(format!("Moved: now {place}"));
        if keys {
            focus::later(format!("[data-card=\"{id}\"] .wa-board-card__handle"));
        }
        if let Some(back) = back {
            let undo = Callback::new(move |()| {
                let back = back.clone();
                actions::shift(app, back);
            });
            app.toasts.with_action(format!("Now {place}"), "Undo", undo);
        }
    }

    /// Adds an empty card and opens it to be typed in.
    pub fn add(self, call: CreatePage) {
        let app = self.app();
        spawn_local(async move {
            match app.call(&call).await {
                Ok(id) => {
                    reload(app, self.outline).await;
                    let _gone = self.editing.try_set(Some(id));
                    changes::bump();
                    app.refresh_titles();
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    }
}
