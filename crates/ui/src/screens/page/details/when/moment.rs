//! One end of the date of the page on screen, picked through the story calendar and saved
//! like every other detail.

use leptos::prelude::{Callback, IntoView, Memo, RwSignal, With, component, view};
use wa_domain::{StoryCalendar, StoryDate, StoryMoment};

use super::super::super::session::PageState;
use super::change;
use super::field::{Edit, MomentInputs};
use crate::state::use_app;

/// Id of the list of day parts the time fields suggest.
pub const DAY_PARTS_LIST: &str = "wa-day-parts";

/// Which moment of a date a picker edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// When it starts.
    Start,
    /// When it ends.
    End,
}

/// The moment `end` of `date`.
pub const fn pick(date: &StoryDate, end: End) -> Option<&StoryMoment> {
    match end {
        End::Start => Some(&date.start),
        End::End => date.end.as_ref(),
    }
}

/// Makes `edit` to the moment `end` of `date`, if it has one.
fn edit_end(date: &mut StoryDate, end: End, edit: Edit) {
    let moment = match end {
        End::Start => Some(&mut date.start),
        End::End => date.end.as_mut(),
    };
    if let Some(moment) = moment {
        edit.apply(moment);
    }
}

/// The picker of one moment.
#[component]
pub fn MomentPicker(
    /// The page on screen.
    state: PageState,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
    /// Which moment.
    end: End,
    /// What it is called: "On", "Born"…
    label: Memo<&'static str>,
) -> impl IntoView {
    let app = use_app();
    let moment = Memo::new(move |_| {
        state.meta.with(|meta| {
            let date = meta.story_date.as_ref();
            date.and_then(|date| pick(date, end)).cloned()
        })
    });
    let set = Callback::new(move |edit: Edit| {
        let typed = matches!(edit, Edit::Time(_));
        change(app, state, typed, |date| {
            if let Some(date) = date {
                edit_end(date, end, edit);
            }
        });
    });
    view! {
        <MomentInputs moment=moment calendar=calendar label=label change=set times=Some(DAY_PARTS_LIST.to_owned()) />
    }
}
