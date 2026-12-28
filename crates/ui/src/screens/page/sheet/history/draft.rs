//! What the form about a change holds, and what saving it does. Pure.

use wa_domain::{FieldChange, FieldValue, StoryMoment};

use super::super::changes::act::{Fact, Since};

/// Nothing says when the change happens.
pub const SAY_WHEN: &str = "Pick the scene or the date it changes.";
/// Nothing says when it goes back.
pub const SAY_BACK: &str = "Pick the scene or the date it goes back.";
/// Letters in a number field.
pub const A_NUMBER: &str = "Type a whole number, such as 42.";

/// What the form is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A new change.
    Add,
    /// Another date or value for a change, by its place in story order.
    Edit(usize),
    /// Another value before any change.
    Start,
}

/// Whether what held before returns after a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Back {
    /// It does not.
    Never,
    /// It does, and the date is not said yet.
    Unsaid,
    /// It does, from this date on.
    On(Since),
}

/// The form as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// What it is for.
    pub purpose: Purpose,
    /// The value there is now holds only from the date on.
    pub later: bool,
    /// When it changes, once said.
    pub since: Option<Since>,
    /// What it becomes; nothing known without it.
    pub then: Option<FieldValue>,
    /// Something is typed that is no value of the field.
    pub wrong: bool,
    /// Whether it goes back again.
    pub back: Back,
}

impl Draft {
    /// The fact with what the form says.
    ///
    /// # Errors
    ///
    /// Something is missing or cannot be, in plain words.
    pub fn act(self, fact: Fact) -> Result<Fact, &'static str> {
        let later = self.later && offers_later(self.purpose, &fact);
        if self.wrong && !later {
            return Err(A_NUMBER);
        }
        if self.purpose == Purpose::Start {
            return Ok(fact.with_start(self.then));
        }
        let since = self.since.ok_or(SAY_WHEN)?;
        let back = match self.back {
            Back::Never => None,
            Back::Unsaid => return Err(SAY_BACK),
            Back::On(then) => Some(then),
        };
        match self.purpose {
            Purpose::Edit(at) => fact.edit(at, since, self.then, back),
            Purpose::Add | Purpose::Start if later => fact.only_later(since, back),
            Purpose::Add | Purpose::Start => fact.add(since, self.then, back),
        }
    }
}

/// Whether the form asks if the value holds at first or only later: for the first change of a
/// field that has a value.
pub const fn offers_later(purpose: Purpose, fact: &Fact) -> bool {
    matches!(purpose, Purpose::Add) && fact.start.is_some() && fact.changes.is_empty()
}

/// What the form is for once the fact it was opened on (`seen`) became `now`: the same change
/// if it is still there, else a new one, so nothing typed is lost.
pub fn follow(purpose: Purpose, seen: &Fact, now: &Fact) -> Purpose {
    let Purpose::Edit(at) = purpose else {
        return purpose;
    };
    let same = |change: &FieldChange| now.changes.iter().position(|held| held == change);
    let found = seen.changes.get(at).and_then(same);
    found.map_or(Purpose::Add, Purpose::Edit)
}

/// The date a form starts from when none is said: that of the last change, else of the first
/// dated scene.
pub fn near(fact: &Fact, scenes: Option<&StoryMoment>) -> StoryMoment {
    let day = fact.changes.last().map(|change| change.from.day);
    let day = day.or_else(|| scenes.map(|at| at.day));
    StoryMoment::on(day.unwrap_or(0))
}

#[cfg(test)]
mod tests;
