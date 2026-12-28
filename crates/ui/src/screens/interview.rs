//! Interview mode (`/page/:id/interview`): a character or place sheet, one question per
//! screen, with Back, Skip and Next, then a finish screen leading back to the page.
//!
//! Answers are saved into the page's sheet as they are typed, through the page screen's own
//! state and save queue. `?step=3` opens at the third question, `?step=done` at the end.

pub mod answer;
pub mod finish;
pub mod flow;
pub mod later;
pub mod prompts;

use leptos::either::EitherOf5;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callable, Callback, ClassAttribute, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoView, Memo, RwSignal, Set, StyleAttribute, Update, With,
    WithUntracked, component, on_cleanup, view,
};
use leptos_router::hooks::{use_location, use_params_map};
use wa_domain::{PageId, StoryCalendar};

use self::answer::Answer;
use self::finish::finish;
use self::flow::{Question, Step, Walk, can_interview, questions};
use self::later::LaterChanges;
use self::prompts::language;
use super::PaneBody;
use super::page::details::when::calendar;
use super::page::editor::EditorRef;
use super::page::session::PageState;
use super::page::text::shown_title;
use super::page::{page_id, saver};
use crate::components::{Button, ButtonStyle, EmptyState, TopBar};
use crate::state::{AppState, lock, use_app};

/// The interview screen.
#[component]
pub fn InterviewScreen() -> impl IntoView {
    let app = use_app();
    let state = PageState::new();
    let editor = EditorRef::new();
    let id = follow_address(app, state, editor);
    let asked = Memo::new(move |_| asked(app, state));
    let calendar = calendar(app);
    let walk = RwSignal::new(Walk::new(0));
    let wanted = crate::start::pairs(&crate::start::search())
        .find(|(key, _)| *key == "step")
        .map(|(_, value)| value.to_owned());
    Effect::new(move |_| {
        let len = asked.with(Vec::len);
        if walk.with_untracked(Walk::len) != len {
            walk.set(Walk::starting(len, wanted.as_deref()));
        }
    });
    let back = move || {
        id.get()
            .map_or_else(|| "/wiki".to_owned(), |id| format!("/page/{id}"))
    };
    let title = move || state.meta.with(|meta| shown_title(&meta.title));
    let body = move || match (
        state.missing.get(),
        id.get(),
        state.view.with(Option::is_some),
    ) {
        (true, _, _) | (false, None, _) => EitherOf5::A(view! {
            <EmptyState icon="search" title="This page is not here" body="It may be in the trash, or the link is out of date.">
                <a class="wa-btn wa-btn--tonal" href="/wiki">"Open the wiki"</a>
            </EmptyState>
        }),
        (false, Some(_), false) => {
            EitherOf5::B(view! { <p class="wa-interview__summary">"Opening the sheet…"</p> })
        },
        (false, Some(id), true) if asked.with(Vec::is_empty) => EitherOf5::C(view! {
            <EmptyState icon="person" title="No sheet to fill" body="Only character, place and lore pages with sheet fields have an interview.">
                <a class="wa-btn wa-btn--tonal" href=format!("/page/{id}")>"Back to the page"</a>
            </EmptyState>
        }),
        (false, Some(id), true) => match walk.with(Walk::step) {
            Step::Asking(at) => EitherOf5::D(ask((state, calendar), walk, asked, at)),
            Step::Done => EitherOf5::E(finish(state, walk, asked, id)),
        },
    };
    view! {
        {move || view! { <TopBar title=title() overline="Interview" back=back() /> }}
        <PaneBody class="wa-interview-pane">{body}</PaneBody>
    }
}

/// Opens the page the address names and keeps the app's current page in step; saves what
/// waits when the screen goes. Gives the page's id.
///
/// The next screen is already up, and may have loaded the page, when this one goes: what
/// waits is saved as soon as the address changes, and a page screen there owns the save
/// queue and the current page, so they are left alone.
fn follow_address(app: AppState, state: PageState, editor: EditorRef) -> Memo<Option<PageId>> {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        params
            .with(|params| params.get("id"))
            .as_deref()
            .and_then(page_id)
    });
    Effect::new(move |_| {
        let id = id.get();
        app.current_page.set(id);
        match id {
            Some(id) => state.open(app, editor, id, None),
            None => state.missing.set(true),
        }
    });
    let location = use_location();
    let here = location.pathname.get_untracked();
    Effect::new(move |_| {
        if location.pathname.get() != here {
            state.save_now(app);
        }
    });
    lock::keep(move || {
        state.save_now(app);
        None
    });
    on_cleanup(move || {
        state.flush(app, editor);
        if !location.pathname.get_untracked().starts_with("/page/") {
            saver::close();
            app.current_page.set(None);
        }
    });
    id
}

/// The questions for the page loaded, in the language the edit lens would use.
fn asked(app: AppState, state: PageState) -> Vec<Question> {
    let setting = app.settings.with(|settings| settings.editor.lens_language);
    state.view.with(|view| {
        let Some(view) = view else {
            return Vec::new();
        };
        let Some(spec) = view.template.as_ref().filter(|spec| can_interview(spec)) else {
            return Vec::new();
        };
        let meta = &view.page.meta;
        let sample = format!("{}\n{}", meta.synopsis, view.page.body);
        questions(spec, &shown_title(&meta.title), language(setting, &sample))
    })
}

/// One question: its progress, prompt, answer and the buttons.
fn ask(
    (state, calendar): (PageState, RwSignal<StoryCalendar>),
    walk: RwSignal<Walk>,
    asked: Memo<Vec<Question>>,
    at: usize,
) -> impl IntoView {
    let question = asked.with_untracked(|asked| asked.get(at).cloned());
    let last = at + 1 >= walk.with_untracked(Walk::len);
    let next = Callback::new(move |()| walk.update(Walk::next));
    question.map(|question| {
        let label = question.label.clone();
        let prompt = question.prompt.clone();
        let key = question.key.clone();
        view! {
            <div class="wa-interview">
                <Progress walk=walk />
                <p class="wa-interview__label">{label}</p>
                <h2 class="wa-interview__prompt">{prompt}</h2>
                <div class="wa-interview__answer">
                    <Answer state=state question=question next=next />
                </div>
                <LaterChanges state=state key=key calendar=calendar />
                <div class="wa-interview__nav">
                    <Button variant=ButtonStyle::Text icon="arrow_back" attr:disabled=at == 0 on:click=move |_| walk.update(Walk::back)>"Back"</Button>
                    <span class="wa-interview__gap"></span>
                    <Button variant=ButtonStyle::Text on:click=move |_| walk.update(Walk::skip)>"Skip"</Button>
                    <Button on:click=move |_| next.run(())>{if last { "Finish" } else { "Next" }}</Button>
                </div>
            </div>
        }
    })
}

/// "3 of 9" and a bar.
#[component]
pub fn Progress(
    /// Where the interview stands.
    walk: RwSignal<Walk>,
) -> impl IntoView {
    let (counter, fraction, len) =
        walk.with_untracked(|walk| (walk.counter(), walk.fraction(), walk.len()));
    let width = format!("width: {:.1}%", fraction * 100.0);
    let now = (fraction * f64::from(u32::try_from(len).unwrap_or(0)))
        .round()
        .to_string();
    view! {
        <div class="wa-interview__progress">
            <span class="wa-interview__counter">{counter}</span>
            <div
                class="wa-interview__bar"
                role="progressbar"
                aria-label="Questions"
                aria-valuemin="0"
                aria-valuemax=len.to_string()
                aria-valuenow=now
            >
                <span class="wa-interview__fill" style=width></span>
            </div>
        </div>
    }
}
