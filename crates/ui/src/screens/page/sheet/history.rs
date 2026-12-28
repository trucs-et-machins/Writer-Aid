//! The whole history of one fact: what holds before any change, each change with its date,
//! and the form that adds or edits one. A bottom sheet on phones, a dialog on wider windows.
//!
//! What the form holds lives here, beside the dialog, so turning a phone keeps it.

pub mod draft;
pub mod form;
pub mod rows;
pub mod since;

use leptos::either::Either;
use leptos::prelude::{
    ClassAttribute, ElementChild, Get, GetUntracked, GetValue, GlobalAttributes, IntoView,
    RwSignal, Set, StoredValue, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetTimeline, TimelineEntry};
use wa_domain::{FieldDef, PageId, StoryCalendar};

use self::draft::Purpose;
use self::form::{Form, FormView};
use self::rows::{News, Rows};
use super::super::details::when::calendar;
use super::super::session::PageState;
use super::changes::act::{CHANGED, Fact, Refused, save};
use crate::components::{BottomSheet, Dialog};
use crate::platform::focus;
use crate::state::{AppState, WindowClass, lock, use_app};

/// The first control of what the dialog shows, focused when that changes.
const FIRST: &str =
    ".wa-facts :is(input, select, textarea, .wa-facts__undo, .wa-facts__add):not(:disabled)";

/// The history dialog of a sheet: which fact, and what it shows. Each field is a cheap handle.
#[derive(Clone, Copy, Debug)]
pub struct History {
    /// The page whose sheet it is.
    pub state: PageState,
    /// Shown while true.
    pub open: RwSignal<bool>,
    /// The field it is about.
    pub def: RwSignal<Option<FieldDef>>,
    /// What the form does; the list of changes shows without it.
    pub purpose: RwSignal<Option<Purpose>>,
    /// What the form holds.
    pub form: StoredValue<Form>,
    /// What the last action led to.
    pub news: RwSignal<News>,
    /// Dated scenes, once loaded.
    pub timeline: RwSignal<Option<Vec<TimelineEntry>>>,
    /// The story calendar.
    pub calendar: RwSignal<StoryCalendar>,
}

impl History {
    /// Closed; owned by the calling component, which keeps typed text through a lock.
    pub fn new(app: AppState, state: PageState) -> Self {
        let history = Self {
            state,
            open: RwSignal::new(false),
            def: RwSignal::new(None),
            purpose: RwSignal::new(None),
            form: StoredValue::new(Form::new()),
            news: RwSignal::new(News::Nothing),
            timeline: RwSignal::new(None),
            calendar: calendar(app),
        };
        lock::keep(move || history.typing());
        history
    }

    /// Text typed in the open form and not saved.
    pub fn typing(self) -> Option<String> {
        let typing = self.open.get_untracked() && self.purpose.with_untracked(Option::is_some);
        typing.then(|| self.form.get_value().unsent()).flatten()
    }

    /// Opens the history of the field `def`, with the scenes as they are dated now.
    pub fn show(self, app: AppState, def: FieldDef) {
        self.def.set(Some(def));
        self.list();
        self.news.set(News::Nothing);
        self.timeline.set(None);
        self.open.set(true);
        spawn_local(async move {
            let found = app.call(&GetTimeline).await;
            self.timeline
                .set(Some(found.map_or_else(|_| Vec::new(), |line| line.dated)));
        });
    }

    /// Goes back from the form to the list of changes.
    pub fn list(self) {
        self.purpose.set(None);
        if self.news.with_untracked(|news| *news != News::Stale) {
            self.news.set(News::Nothing);
        }
        focus::later(FIRST.to_owned());
    }

    /// Opens the form for `purpose`, with nothing said about when unless it edits a change.
    pub fn ask(self, purpose: Purpose) {
        let scenes = self
            .timeline
            .with_untracked(|line| line.clone().unwrap_or_default());
        self.form
            .get_value()
            .load(purpose, &self.fact_now(), &scenes);
        self.news.set(News::Nothing);
        self.purpose.set(Some(purpose));
        focus::later(FIRST.to_owned());
    }

    /// The fact as the sheet holds it (tracked).
    pub fn fact(self) -> Fact {
        self.def.with(|def| {
            let key = def.as_ref().map(|def| &def.key);
            key.map_or_default(|key| self.state.meta.with(|meta| Fact::of(meta, key)))
        })
    }

    fn fact_now(self) -> Fact {
        self.def.with_untracked(|def| {
            let key = def.as_ref().map(|def| &def.key);
            key.map_or_default(|key| self.state.meta.with_untracked(|meta| Fact::of(meta, key)))
        })
    }

    /// Does `act` to the fact and saves the sheet, if the fact still is what was `seen`; true
    /// if it did. Otherwise nothing is saved and the writer is told.
    pub fn save(
        self,
        app: AppState,
        seen: &Fact,
        act: impl FnOnce(Fact) -> Result<Fact, &'static str>,
    ) -> bool {
        let Some(key) = self
            .def
            .with_untracked(|def| Some(def.as_ref()?.key.clone()))
        else {
            return false;
        };
        let mut meta = self.state.meta.get_untracked();
        match save(&mut meta, &key, seen, act) {
            Ok(()) => {
                self.state.edit(app, false, |held| *held = meta);
                self.news.set(News::Nothing);
                true
            },
            Err(Refused::Changed) => {
                self.news.set(News::Stale);
                false
            },
            Err(Refused::Wrong(_)) => false,
        }
    }
}

/// The dialog.
#[component]
pub fn HistoryDialog(
    /// What it shows.
    history: History,
) -> impl IntoView {
    let app = use_app();
    let title = move || {
        history.def.with(|def| {
            def.as_ref()
                .map_or_else(String::new, |def| def.label.clone())
        })
    };
    move || {
        let open = history.open;
        let body = move || view! { <Body history=history /> };
        if app.window.get() == WindowClass::Compact {
            Either::Left(
                view! { <BottomSheet open=open title=title closable=true>{body()}</BottomSheet> },
            )
        } else {
            Either::Right(view! { <Dialog open=open headline=title>{body()}</Dialog> })
        }
    }
}

/// The list of changes or the form, with a word when the fact changed elsewhere.
#[component]
fn Body(history: History) -> impl IntoView {
    let shown = move || {
        history.open.get().then(|| {
            if history.purpose.with(Option::is_some) {
                Either::Left(view! { <FormView history=history /> })
            } else {
                Either::Right(view! { <Rows history=history /> })
            }
        })
    };
    view! {
        <div class="wa-facts">
            <div role="status">
                {move || history.news.with(|news| *news == News::Stale).then(|| view! { <p class="wa-facts__stale">{CHANGED}</p> })}
            </div>
            {shown}
        </div>
    }
}

/// The field the address asks for with `?facts=<key>`, if it is the address of page `id`.
pub fn asked(path: &str, search: &str, id: PageId) -> Option<String> {
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let page = (parts.next() == Some("page"))
        .then(|| parts.next())
        .flatten()?;
    if parts.next().is_some() || super::super::page_id(page) != Some(id) {
        return None;
    }
    let (_, key) = crate::start::pairs(search).find(|(name, _)| *name == "facts")?;
    Some(key.to_owned())
}

/// The form the demo opens with `&change=add`, `start` or the number of a change (from 0).
pub fn asked_form(search: &str) -> Option<Purpose> {
    let (_, value) = crate::start::pairs(search).find(|(name, _)| *name == "change")?;
    match value {
        _ if !cfg!(feature = "demo") => None,
        "add" => Some(Purpose::Add),
        "start" => Some(Purpose::Start),
        number => number.parse().ok().map(Purpose::Edit),
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::asked;

    #[test]
    fn the_address_names_a_field_of_its_own_page_only() {
        let (id, other) = (PageId::from_bytes([1; 16]), PageId::from_bytes([2; 16]));
        let path = format!("/page/{id}");
        let found = asked(&path, "?details&facts=home&theme=dark", id);
        assert_eq!(found.as_deref(), Some("home"));
        assert_eq!(asked(&path, "?facts=home", other), None, "the page before");
        assert_eq!(asked(&path, "?at=3", id), None, "not asked");
        let interview = format!("{path}/interview");
        assert_eq!(asked(&interview, "?facts=home", id), None, "another screen");
    }
}
