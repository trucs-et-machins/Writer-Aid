//! The story days a relationship holds, in its dialog: a first and a last day, each optional
//! and both included (ADR 0038).

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, ElementChild, IntoView, RwSignal, Show, Signal, Update,
    With, component, view,
};
use wa_domain::{StoryCalendar, StoryMoment};

use super::super::when::field::{Edit, MomentInputs};
use super::form::Form;
use crate::components::{Button, ButtonStyle, IconButton};

/// Which day of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The first day it holds.
    First,
    /// The last day it holds.
    Last,
}

impl End {
    const fn of(self, form: &Form) -> Option<i64> {
        match self {
            Self::First => form.start,
            Self::Last => form.end,
        }
    }

    /// Sets or clears the day.
    pub const fn put(self, form: &mut Form, day: Option<i64>) {
        match self {
            Self::First => form.start = day,
            Self::Last => form.end = day,
        }
    }
}

/// The day a new date starts from: the other one, so both read close together.
pub fn first_guess(form: &Form) -> i64 {
    form.start.or(form.end).unwrap_or_default()
}

/// Both days of the form.
#[component]
pub fn Days(
    /// The form.
    form: RwSignal<Form>,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
) -> impl IntoView {
    view! {
        <div class="wa-relation-form__days wa-when">
            <Day form=form calendar=calendar end=End::First label="From" add="Add when it begins" />
            <Day form=form calendar=calendar end=End::Last label="Until" add="Add when it ends" />
        </div>
    }
}

#[component]
fn Day(
    form: RwSignal<Form>,
    calendar: RwSignal<StoryCalendar>,
    end: End,
    label: &'static str,
    add: &'static str,
) -> impl IntoView {
    let day = move || form.with(|form| end.of(form));
    let moment = Signal::derive(move || day().map(StoryMoment::on));
    let change = Callback::new(move |edit: Edit| {
        if let Edit::Day(picked) = edit {
            form.update(|form| end.put(form, Some(picked)));
        }
    });
    let start = move |_| {
        form.update(|form| {
            let guess = first_guess(form);
            end.put(form, Some(guess));
        });
    };
    let clear = move |_| form.update(|form| end.put(form, None));
    view! {
        <Show
            when=move || day().is_some()
            fallback=move || view! {
                <Button variant=ButtonStyle::Text icon="add" on:click=start>{add}</Button>
            }
        >
            <div class="wa-relation-form__day">
                <MomentInputs moment=moment calendar=calendar label=Signal::derive(move || label) change=change times=None />
                <IconButton icon="close" label=format!("Remove “{label}”") on:click=clear />
            </div>
        </Show>
    }
}

/// "from 1 Rain 312 until 9 Ember 313", or nothing without days.
pub fn span(start: Option<i64>, end: Option<i64>, calendar: &StoryCalendar) -> Option<String> {
    let start = start.map(|day| format!("from {}", calendar.day_name(day)));
    let end = end.map(|day| format!("until {}", calendar.day_name(day)));
    let parts: Vec<String> = start.into_iter().chain(end).collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

#[cfg(test)]
mod tests {
    use wa_domain::StoryCalendar;

    use super::{End, first_guess, span};
    use crate::screens::page::details::relations::form::Form;

    #[test]
    fn a_second_day_starts_from_the_first() {
        let mut form = Form::default();
        assert_eq!(first_guess(&form), 0);
        End::First.put(&mut form, Some(40));
        assert_eq!(first_guess(&form), 40);
        End::Last.put(&mut form, Some(50));
        End::First.put(&mut form, None);
        assert_eq!((form.start, form.end), (None, Some(50)));
        assert_eq!(first_guess(&form), 50);
    }

    #[test]
    fn days_read_in_the_calendar() {
        let plain = StoryCalendar::default();
        assert_eq!(span(None, None, &plain), None);
        assert_eq!(span(Some(0), None, &plain).as_deref(), Some("from Day 1"));
        assert_eq!(
            span(Some(0), Some(4), &plain).as_deref(),
            Some("from Day 1 until Day 5")
        );
    }
}
