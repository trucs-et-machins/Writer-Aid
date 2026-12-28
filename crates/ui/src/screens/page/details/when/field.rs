//! Fields for one moment in the story: year, month and day through the calendar (or a plain
//! day number without months), and a time of day. [`MomentField`] edits a signal, so any
//! form can hold a date.

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoView, Memo, OnAttribute, PropAttribute, RwSignal, Signal,
    Update, With, WithUntracked, component, event_target_value, view,
};
use wa_domain::{CalendarDate, DAY_PARTS, StoryCalendar, StoryMoment, from_plain_day, plain_day};

use crate::components::next_id;

/// One change to a moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Another day, picked.
    Day(i64),
    /// Another time of day, as typed.
    Time(String),
}

impl Edit {
    /// Makes the change to `moment`.
    pub fn apply(self, moment: &mut StoryMoment) {
        match self {
            Self::Day(day) => moment.day = day,
            Self::Time(time) => moment.time = time,
        }
    }
}

/// The day number of `date` with one part changed; the day is kept within its month.
pub fn moved(calendar: &StoryCalendar, date: CalendarDate) -> Option<i64> {
    let days = calendar.months.get(date.month)?.days;
    calendar.day(CalendarDate {
        day: date.day.clamp(1, days),
        ..date
    })
}

/// A date held by a form.
#[component]
pub fn MomentField(
    /// The moment edited.
    moment: RwSignal<StoryMoment>,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
    /// What it is called: "When", "Until"…
    #[prop(into)]
    label: Signal<&'static str>,
    /// Whether a time of day can be typed.
    with_time: bool,
) -> impl IntoView {
    let shown = Signal::derive(move || Some(moment.get()));
    let change = Callback::new(move |edit: Edit| moment.update(|moment| edit.apply(moment)));
    let parts = with_time.then(|| next_id("day-parts"));
    let list = parts.clone().map(|id| view! { <DayParts id=id /> });
    view! {
        <MomentInputs moment=shown calendar=calendar label=label change=change times=parts />
        {list}
    }
}

/// The inputs of one moment, with what each change does.
#[component]
pub fn MomentInputs(
    /// The moment shown, if any.
    #[prop(into)]
    moment: Signal<Option<StoryMoment>>,
    /// The story calendar.
    calendar: RwSignal<StoryCalendar>,
    /// What it is called.
    #[prop(into)]
    label: Signal<&'static str>,
    /// Takes each change.
    change: Callback<Edit>,
    /// Id of the [`DayParts`] the time suggests; no time without it.
    times: Option<String>,
) -> impl IntoView {
    let months = Memo::new(move |_| calendar.with(|calendar| calendar.year_days().is_some()));
    let time = move || moment.with(|shown| shown.as_ref().map_or_default(|m| m.time.clone()));
    let on_time = move |event| change.run(Edit::Time(event_target_value(&event)));
    let parts = move || {
        if months.get() {
            Either::Left(view! { <DateParts moment=moment calendar=calendar change=change /> })
        } else {
            Either::Right(view! { <PlainDay moment=moment change=change /> })
        }
    };
    view! {
        <div class="wa-when__moment" role="group" aria-label=move || label.get()>
            <span class="wa-sheet-field__label">{move || label.get()}</span>
            <div class="wa-when__parts">
                {parts}
                {times.map(|list| view! {
                    <input
                        class="wa-sheet-field__input wa-when__time"
                        list=list
                        autocomplete="off"
                        aria-label="Time of day"
                        placeholder="Time of day"
                        prop:value=time
                        on:input=on_time
                    />
                })}
            </div>
        </div>
    }
}

/// The parts of the day a time field suggests.
#[component]
pub fn DayParts(
    /// The id time fields name.
    id: String,
) -> impl IntoView {
    let parts = DAY_PARTS
        .iter()
        .map(|(part, _)| view! { <option value=*part></option> });
    view! { <datalist id=id>{parts.collect_view()}</datalist> }
}

/// One change to a calendar date.
type Turn = Box<dyn FnOnce(&mut CalendarDate)>;

/// Year, month and day selectors.
#[component]
fn DateParts(
    moment: Signal<Option<StoryMoment>>,
    calendar: RwSignal<StoryCalendar>,
    change: Callback<Edit>,
) -> impl IntoView {
    let parts = Memo::new(move |_| {
        let day = moment.with(|shown| shown.as_ref().map(|m| m.day))?;
        calendar.with(|calendar| calendar.date(day))
    });
    let month_days = Memo::new(move |_| {
        let at = parts.get().map_or(0, |date| date.month);
        calendar.with(|calendar| calendar.months.get(at).map_or(1, |month| month.days))
    });
    let to = move |turn: Turn| {
        let Some(mut date) = parts.get_untracked() else {
            return;
        };
        turn(&mut date);
        if let Some(day) = calendar.with_untracked(|calendar| moved(calendar, date)) {
            change.run(Edit::Day(day));
        }
    };
    let on_year = move |event| {
        if let Ok(year) = event_target_value(&event).trim().parse::<i64>() {
            to(Box::new(move |date| date.year = year));
        }
    };
    let on_month = move |event| {
        if let Ok(month) = event_target_value(&event).parse::<usize>() {
            to(Box::new(move |date| date.month = month));
        }
    };
    let on_day = move |event| {
        if let Ok(day) = event_target_value(&event).parse::<u32>() {
            to(Box::new(move |date| date.day = day));
        }
    };
    let year = move || parts.get().map_or_default(|date| date.year.to_string());
    let month_options = move || {
        let names: Vec<String> =
            calendar.with(|c| (0..c.months.len()).map(|at| c.month_name(at)).collect());
        names.into_iter().enumerate().map(|(at, name)| view! {
            <option value=at.to_string() prop:selected=move || parts.get().is_some_and(|date| date.month == at)>{name}</option>
        }).collect_view()
    };
    let day_options = move || {
        (1..=month_days.get()).map(|day| view! {
            <option value=day.to_string() prop:selected=move || parts.get().is_some_and(|date| date.day == day)>{day.to_string()}</option>
        }).collect_view()
    };
    view! {
        <select class="wa-sheet-field__input wa-when__day" aria-label="Day" on:change=on_day>{day_options}</select>
        <select class="wa-sheet-field__input wa-when__month" aria-label="Month" on:change=on_month>{month_options}</select>
        <input class="wa-sheet-field__input wa-when__year" aria-label="Year" inputmode="numeric" autocomplete="off" prop:value=year on:input=on_year />
    }
}

/// A plain day number, for calendars without months.
#[component]
fn PlainDay(moment: Signal<Option<StoryMoment>>, change: Callback<Edit>) -> impl IntoView {
    let shown = move || {
        moment.with(|shown| {
            shown
                .as_ref()
                .map_or_default(|m| plain_day(m.day).to_string())
        })
    };
    let on_day = move |event| {
        let typed = event_target_value(&event).trim().parse::<i64>().ok();
        if let Some(number) = typed.and_then(from_plain_day) {
            change.run(Edit::Day(number));
        }
    };
    view! {
        <span class="wa-when__unit">"Day"</span>
        <input class="wa-sheet-field__input wa-when__year" aria-label="Day number" inputmode="numeric" autocomplete="off" prop:value=shown on:input=on_day />
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::{CalendarDate, Extra, Month, StoryCalendar, StoryMoment};

    use super::{Edit, moved};

    #[test]
    fn a_day_past_the_end_of_a_shorter_month_moves_to_its_last_day() {
        let month = |days| Month {
            name: String::new(),
            days,
            extra: Extra::new(),
        };
        let calendar = StoryCalendar {
            months: vec![month(30), month(5)],
            ..StoryCalendar::default()
        };
        let date = CalendarDate {
            year: 1,
            month: 1,
            day: 30,
        };
        assert_eq!(moved(&calendar, date), Some(34));
        assert_eq!(moved(&calendar, CalendarDate { month: 7, ..date }), None);
    }

    #[test]
    fn a_change_leaves_the_rest_of_the_moment_alone() {
        let mut at = StoryMoment::on(4);
        Edit::Time("dusk".to_owned()).apply(&mut at);
        Edit::Day(9).apply(&mut at);
        assert_eq!((at.day, at.time.as_str()), (9, "dusk"));
    }
}
