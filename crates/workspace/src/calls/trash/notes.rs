//! What a trashed page says outside its text: status, story date, calendar, template fields,
//! and the notes other records hold about it.

use wa_domain::{MarkKind, MarkRecord, PageId, PageMeta, Status, StoryCalendar, StoryDate};

use crate::calls::story;
use crate::state::State;
use crate::text::head;

/// Longest passage quoted beside a mark's note, in characters.
const QUOTE: usize = 80;

/// The notes on the reading marks, relationships and pins a deletion of `id` takes.
pub(super) fn about(state: &State, id: PageId) -> Vec<(String, String)> {
    let title = |end: PageId| match state.pages.get(&end) {
        Some(page) => page.meta.title.clone(),
        None => "(missing page)".to_owned(),
    };
    let marks = state.marks.values().filter_map(|record| match record {
        MarkRecord::Live(mark) if mark.page == id => {
            let quote = head(&mark.anchor.quote, QUOTE);
            Some((
                format!("{}: “{quote}”", mark_name(mark.kind)),
                mark.note.clone(),
            ))
        },
        MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
    });
    let marks = marks.filter(|(_, note)| !note.trim().is_empty());
    let relations = state.relations.values().filter(|it| it.touches(id));
    let relations = relations.map(|it| {
        let line = format!("{} — {} — {}", title(it.from), it.label, title(it.to));
        (line, it.note.clone())
    });
    let pins = state.pins.all();
    let pins = pins.filter(|pin| (pin.map == id || pin.page == id) && !pin.label.is_empty());
    let pins = pins.map(|pin| {
        let line = format!("Pin for {} on {}", title(pin.page), title(pin.map));
        (line, pin.label.clone())
    });
    marks.chain(relations).chain(pins).collect()
}

const fn mark_name(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Fix => "Fix",
        MarkKind::Cut => "Cut",
        MarkKind::Check => "Check fact",
        MarkKind::Idea => "Idea",
        MarkKind::Good => "Good",
        MarkKind::Setup => "Setup",
        MarkKind::Payoff => "Payoff",
    }
}

/// The rows before the sheet: status, story date, a calendar's names, a template's fields.
pub(super) fn facts(state: &State, meta: &PageMeta) -> Vec<(String, String)> {
    let status = meta.status.map(|status| match status {
        Status::Idea => "Idea",
        Status::Draft => "Draft",
        Status::Revised => "Revised",
        Status::Final => "Final",
    });
    let calendar = meta.calendar.as_ref();
    let fields = meta.template.as_ref().map(|spec| {
        let lines = spec.fields.iter().map(|field| match field.help.trim() {
            "" => field.label.clone(),
            help => format!("{}: {help}", field.label),
        });
        lines.collect::<Vec<_>>().join("\n")
    });
    [
        ("Status", status.map(str::to_owned)),
        (
            "Story date",
            meta.story_date.as_ref().map(|it| date(state, it)),
        ),
        ("Months", calendar.map(months)),
        ("Weekdays", calendar.map(|it| it.weekdays.join(", "))),
        ("Years", calendar.map(|it| it.year_format.clone())),
        ("Fields", fields),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label.to_owned(), value?)))
    .collect()
}

/// "Thaw (30 days), Rain (31 days)".
pub(super) fn months(calendar: &StoryCalendar) -> String {
    let names = calendar.months.iter().enumerate();
    let names =
        names.map(|(at, month)| format!("{} ({} days)", calendar.month_name(at), month.days));
    names.collect::<Vec<_>>().join(", ")
}

/// A story date as the calendar in use names it.
fn date(state: &State, date: &StoryDate) -> String {
    let calendar = story::get(state).calendar;
    let moments = [Some(&date.start), date.end.as_ref()];
    let shown = moments.into_iter().flatten().map(|moment| {
        let day = calendar.day_name(moment.day);
        match moment.time.trim() {
            "" => day,
            time => format!("{day}, {time}"),
        }
    });
    shown.collect::<Vec<_>>().join(" – ")
}
