//! `sheet.as_of`, and what the lens shows as true in a scene (ADR 0038). Read-only.
//!
//! Only days are compared, never times: a change on a day of the scene is shown beside the
//! value before it.

mod named;
mod ties;
mod words;

use wa_api::{ApiError, ChangeThen, FactThen, SheetAsOf, SheetThen};
use wa_domain::{Behavior, Page, PageId, Relation, StoryCalendar, StoryDate, fact_at};

pub(crate) use self::named::{then, wants_date};
pub(crate) use self::words::{Field, fields, label, links_to, path, plain};
use super::story::calendar;
use crate::state::State;

/// The days of a scene and the calendar they read in.
#[derive(Clone, Copy)]
struct Seen<'a> {
    days: (i64, i64),
    calendar: &'a StoryCalendar,
}

impl<'a> Seen<'a> {
    fn new(date: &StoryDate, calendar: &'a StoryCalendar) -> Self {
        Self {
            days: (date.start.day, date.last_day()),
            calendar,
        }
    }
}

/// The sheet `page` as of the binder page `scene`; `NotFound` when either is not here or in
/// the trash.
pub(crate) fn as_of(state: &State, page: PageId, scene: PageId) -> Result<SheetAsOf, ApiError> {
    let live = |id: PageId| {
        let found = state.page(id)?;
        if found.meta.trashed.is_some() {
            return Err(ApiError::NotFound);
        }
        Ok(found)
    };
    let (sheet, from) = (live(page)?, live(scene)?);
    if state.behavior(&from.meta.kind) != Behavior::Manuscript {
        return Err(ApiError::NotFound);
    }
    let calendar = calendar(state);
    let date = from.meta.story_date.as_ref();
    Ok(SheetAsOf {
        scene: state.summary(from),
        when: date.map(|date| date.name(&calendar)),
        sheet: date.map(|date| {
            let seen = Seen::new(date, &calendar);
            let filled = fields(state, &sheet.meta).into_iter().filter(|field| {
                !field.changes.is_empty() || words::told(state, field.start).is_some()
            });
            seen_sheet(state, sheet, filled, &ties::holding(state, seen.days), seen)
        }),
    })
}

/// `facts` and the relationships of `sheet` among `holding`, as they are then.
fn seen_sheet<'a>(
    state: &State,
    sheet: &Page,
    facts: impl Iterator<Item = Field<'a>>,
    holding: &[&Relation],
    seen: Seen<'_>,
) -> SheetThen {
    SheetThen {
        page: state.summary(sheet),
        facts: facts.map(|field| fact(state, field, seen)).collect(),
        relations: ties::of(state, sheet.id, holding, seen),
    }
}

fn fact(state: &State, field: Field<'_>, seen: Seen<'_>) -> FactThen {
    let at = fact_at(field.start, field.changes, seen.days);
    FactThen {
        key: field.key.clone(),
        label: field.label,
        before: words::told(state, at.before),
        during: at
            .during
            .into_iter()
            .map(|change| ChangeThen {
                when: change.from.name(seen.calendar),
                value: words::told(state, change.value.as_ref()),
            })
            .collect(),
    }
}
