//! The dialog that adds a pin or changes its page and label. A refusal is said beside the form;
//! what the writer typed stays in it.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, Effect, ElementChild, Get,
    GlobalAttributes, IntoView, Memo, OnAttribute, PropAttribute, RwSignal, Set, Show, Signal,
    Update, With, WithUntracked, component, event_target_value, view,
};
use wa_domain::{PageId, builtin};

use super::{Problem, count_shown, over_limit};
use crate::components::{Button, ButtonStyle, Dialog, Icon};
use crate::screens::map::edit::{self, Refused, view_draft};
use crate::screens::map::state::MapState;
use crate::screens::map::words_edit::{
    CANCEL, CHANGE_PAGE, CHANGED_FORM, FORM_EDIT, FORM_NEW, LABEL, LABEL_OVER, NO_PAGE_YET, PAGE,
    PICK_PAGE, PIN_ADDED, PIN_SAVED, SAVE, label_count,
};
use crate::screens::page::sheet::links::Picker;
use crate::screens::page::text::shown_title;
use crate::state::{AppState, use_app};

/// The pin form, open while the map's `edit.form_open` is true.
#[component]
pub fn PinForm(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    let app = use_app();
    let edit = state.edit;
    let picking = RwSignal::new(false);
    Effect::new(move |_| {
        if edit.form_open.get() {
            picking.set(edit.form.with_untracked(|form| form.page.is_none()));
        }
    });
    refresh_base(state);
    let headline = move || {
        if edit.form.with(|form| form.id.is_some()) {
            FORM_EDIT
        } else {
            FORM_NEW
        }
    };
    let hint = move || {
        edit.form.with(|form| {
            if form.note.is_empty() {
                match form.problem() {
                    Some(Problem::NoPage) => NO_PAGE_YET.to_owned(),
                    Some(Problem::LongLabel) => LABEL_OVER.to_owned(),
                    None => String::new(),
                }
            } else {
                form.note.clone()
            }
        })
    };
    view! {
        <Dialog open=edit.form_open headline=headline icon="location_on">
            <div class="wa-dialog__body wa-pin-form">
                <PageField state=state picking=picking />
                <LabelField state=state />
                <p class="wa-pin-form__hint" aria-live="polite">{hint}</p>
            </div>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| edit.form_open.set(false)>{CANCEL}</Button>
                <Button attr:disabled=move || edit.form.with(|form| form.problem().is_some())
                    on:click=move |_| save(app, state)>
                    {SAVE}
                </Button>
            </div>
        </Dialog>
    }
}

/// Saves the form for the map, or says why the save was refused.
fn save(app: AppState, state: MapState) {
    let edit = state.edit;
    let Some(call) = edit.form.with_untracked(|form| form.call(state.id, false)) else {
        return;
    };
    let added = edit.form.with_untracked(|form| form.id.is_none());
    edit::save(
        app,
        edit,
        call,
        Callback::new(move |()| {
            edit.form_open.set(false);
            app.toasts.show(if added { PIN_ADDED } else { PIN_SAVED });
        }),
        Callback::new(move |refused: Refused| refuse(edit, refused)),
    );
}

/// Puts a refusal beside the form; a conflict marks the form to take the held pin next time.
fn refuse(edit: edit::Editing, refused: Refused) {
    match refused {
        Refused::Conflict => edit.form.update(|form| {
            form.stale = true;
            CHANGED_FORM.clone_into(&mut form.note);
        }),
        Refused::Words(text) => edit.form.update(|form| form.note = text),
    }
}

/// After a conflict, the form takes the pin as it is now once the map is read again, keeping
/// what the writer typed.
fn refresh_base(state: MapState) {
    Effect::new(move |_| {
        let pins = state.pins();
        state.edit.form.update(|form| {
            if !form.stale {
                return;
            }
            let Some(pin) = form.id.and_then(|id| pins.iter().find(|pin| pin.id == id)) else {
                return;
            };
            let base = view_draft(state.id, pin);
            form.x = base.x;
            form.y = base.y;
            form.base = Some(base);
            form.stale = false;
        });
    });
}

/// The page field: the page chosen, or the picker. Map pages are not offered.
#[component]
fn PageField(
    /// The map's state.
    state: MapState,
    /// Whether the picker is open.
    picking: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let form = state.edit.form;
    let skip = Memo::new(move |_| {
        app.titles.with(|titles| {
            titles
                .iter()
                .filter(|entry| entry.kind.as_str() == builtin::MAP)
                .map(|entry| entry.id)
                .collect::<Vec<PageId>>()
        })
    });
    let title = move || page_title(app, form.with(|form| form.page));
    let pick = Callback::new(move |id: PageId| {
        form.update(|form| form.page = Some(id));
        picking.set(false);
    });
    view! {
        <div class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">{PAGE}</span>
            <div class="wa-sheet-pills">
                <Show when=move || !picking.get() && form.with(|form| form.page.is_some())>
                    <span class="wa-chip wa-chip--assist wa-sheet-pill">
                        <span class="wa-sheet-pill__link"><span class="wa-sheet-pill__title">{title}</span></span>
                        <button type="button" class="wa-sheet-pill__remove" aria-label=CHANGE_PAGE title=CHANGE_PAGE on:click=move |_| picking.set(true)>
                            <Icon name="close" />
                        </button>
                    </span>
                </Show>
                <Show when=move || !picking.get() && form.with(|form| form.page.is_none())>
                    <button type="button" class="wa-chip wa-chip--assist" on:click=move |_| picking.set(true)>
                        <Icon name="add_link" />
                        {PICK_PAGE}
                    </button>
                </Show>
                <Show when=move || picking.get()>
                    <Picker kind=None skip=skip noun="page".to_owned() pick=pick open=picking />
                </Show>
            </div>
        </div>
    }
}

/// The title of a page, as shown; empty while none is chosen.
fn page_title(app: AppState, page: Option<PageId>) -> String {
    let Some(page) = page else {
        return String::new();
    };
    app.titles.with(|titles| {
        titles
            .iter()
            .find(|entry| entry.id == page)
            .map_or_else(String::new, |entry| shown_title(&entry.title))
    })
}

/// The label field, with its count once it is near the limit.
#[component]
fn LabelField(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    let form = state.edit.form;
    let label = Signal::derive(move || form.with(|form| form.label.clone()));
    let count = move || count_shown(&label.get()).map(label_count);
    let over = move || over_limit(&label.get());
    view! {
        <label class="wa-sheet-field wa-sheet-field--wide">
            <span class="wa-sheet-field__label">{LABEL}</span>
            <input class="wa-sheet-field__input" autocomplete="off" prop:value=move || label.get()
                on:input=move |event| {
                    let text = event_target_value(&event);
                    form.update(|form| form.label = text);
                } />
            <span class="wa-pin-form__count" class:wa-pin-form__count--over=over>{count}</span>
        </label>
    }
}
