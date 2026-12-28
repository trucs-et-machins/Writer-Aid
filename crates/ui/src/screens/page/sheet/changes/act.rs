//! What a writer can do to one fact: add, edit and remove changes, set the value before them.
//! Every action works on the form as it is when it is saved, never on an older copy.

use wa_api::EditableMeta;
use wa_domain::{FieldChange, FieldKey, FieldValue, PageId, StoryMoment, add_change, in_order};

/// Shown when the fact is no longer what the dialog was opened on.
pub const CHANGED: &str = "This changed on another device. Check it and save again.";
/// Nothing was known and nothing is said.
pub const SAY_WHAT: &str = "Say what it becomes.";
/// The way back is not after the change.
pub const BACK_EARLY: &str = "It can only go back on a later day.";
/// The way back is not before the next change.
pub const BACK_LATE: &str = "It has to go back before the next change.";

/// One field: its value before any change, and its changes in story order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fact {
    /// What holds before any change.
    pub start: Option<FieldValue>,
    /// What it becomes, and when.
    pub changes: Vec<FieldChange>,
}

/// From when a change holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Since {
    /// The day, and the time as it is shown.
    pub at: StoryMoment,
    /// The scene the date was taken from.
    pub scene: Option<PageId>,
}

/// Why nothing was saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The fact is no longer the one the writer saw.
    Changed,
    /// What was asked cannot be, in plain words.
    Wrong(&'static str),
}

/// Does `act` to the field `key` of `meta`, unless the fact there is no longer `seen`.
///
/// # Errors
///
/// The fact changed since, or `act` refused; `meta` is left as it was.
pub fn save(
    meta: &mut EditableMeta,
    key: &FieldKey,
    seen: &Fact,
    act: impl FnOnce(Fact) -> Result<Fact, &'static str>,
) -> Result<(), Refused> {
    let fact = Fact::of(meta, key);
    if fact != *seen {
        return Err(Refused::Changed);
    }
    act(fact).map_err(Refused::Wrong)?.put(meta, key);
    Ok(())
}

impl Since {
    fn change(self, value: Option<FieldValue>) -> FieldChange {
        FieldChange {
            from: self.at,
            value,
            scene: self.scene,
            extra: wa_domain::Extra::new(),
        }
    }
}

impl Fact {
    /// The fact under `key`.
    pub fn of(meta: &EditableMeta, key: &FieldKey) -> Self {
        let changes = meta.field_changes.get(key).map(Vec::as_slice);
        Self {
            start: meta.fields.get(key).cloned(),
            changes: in_order(changes.unwrap_or_default())
                .into_iter()
                .cloned()
                .collect(),
        }
    }

    fn put(self, meta: &mut EditableMeta, key: &FieldKey) {
        match self.start {
            Some(value) => meta.fields.insert(key.clone(), value),
            None => meta.fields.remove(key),
        };
        if self.changes.is_empty() {
            meta.field_changes.remove(key);
        } else {
            meta.field_changes.insert(key.clone(), self.changes);
        }
    }

    /// Every value it holds at some time.
    pub fn values(&self) -> impl Iterator<Item = &FieldValue> {
        let later = self
            .changes
            .iter()
            .filter_map(|change| change.value.as_ref());
        self.start.iter().chain(later)
    }

    /// The value there is now holds at first; from `since` on it is `value`. With `back`, what
    /// held before returns then.
    ///
    /// # Errors
    ///
    /// It says nothing new, or `back` is not between this change and the next.
    pub fn add(
        mut self,
        since: Since,
        value: Option<FieldValue>,
        back: Option<Since>,
    ) -> Result<Self, &'static str> {
        let unknown = value.is_none();
        let at = self.place(&since.change(value));
        if unknown && self.before(at).is_none() {
            return Err(SAY_WHAT);
        }
        self.back_again(at, back)
    }

    /// The value there is now holds only from `since` on; before, nothing is known.
    ///
    /// # Errors
    ///
    /// `back` is not after `since`, or there is no such value to move.
    pub fn only_later(mut self, since: Since, back: Option<Since>) -> Result<Self, &'static str> {
        let value = self.start.take();
        self.add(since, value, back)
    }

    /// Change `at` holds from `since` on and says `value`. It keeps its place among those of
    /// its day unless its new clock time moves it.
    ///
    /// # Errors
    ///
    /// There is no such change, or `back` is not between it and the next.
    pub fn edit(
        mut self,
        at: usize,
        since: Since,
        value: Option<FieldValue>,
        back: Option<Since>,
    ) -> Result<Self, &'static str> {
        let Some((mut fact, held)) = self.clone().remove(at) else {
            return Err(CHANGED);
        };
        let (day, time) = since.at.order();
        let same_time = time.is_none() || held.from.order().1 == time;
        let stays = held.from.day == day && same_time;
        let mut change = held;
        change.from.day = since.at.day;
        change.from.time = since.at.time;
        change.scene = since.scene;
        change.value = value;
        if let (true, Some(place)) = (stays, self.changes.get_mut(at)) {
            *place = change;
            return self.back_again(at, back);
        }
        let to = fact.place(&change);
        fact.back_again(to, back)
    }

    /// Without change `at`, and that change.
    pub fn remove(mut self, at: usize) -> Option<(Self, FieldChange)> {
        (at < self.changes.len()).then(|| {
            let change = self.changes.remove(at);
            (self, change)
        })
    }

    /// With a removed change back where it was, or as near as its day allows.
    #[must_use]
    pub fn restore(mut self, at: usize, change: FieldChange) -> Self {
        let day = change.from.day;
        let first = self.changes.partition_point(|held| held.from.day < day);
        let last = self.changes.partition_point(|held| held.from.day <= day);
        self.changes.insert(at.clamp(first, last), change);
        self
    }

    /// With another value before any change.
    #[must_use]
    pub fn with_start(mut self, value: Option<FieldValue>) -> Self {
        self.start = value;
        self
    }

    /// Adds `change` in story order and says where it is.
    fn place(&mut self, change: &FieldChange) -> usize {
        add_change(&mut self.changes, change.clone());
        let at = self.changes.iter().rposition(|held| held == change);
        at.unwrap_or_default()
    }

    /// What holds just before change `at`.
    fn before(&self, at: usize) -> Option<&FieldValue> {
        match at.checked_sub(1).and_then(|at| self.changes.get(at)) {
            Some(change) => change.value.as_ref(),
            None => self.start.as_ref(),
        }
    }

    fn back_again(mut self, at: usize, back: Option<Since>) -> Result<Self, &'static str> {
        let Some(back) = back else {
            return Ok(self);
        };
        let day = |n: usize| self.changes.get(n).map(|change| change.from.day);
        if day(at).is_none_or(|day| back.at.day <= day) {
            return Err(BACK_EARLY);
        }
        if day(at + 1).is_some_and(|next| next <= back.at.day) {
            return Err(BACK_LATE);
        }
        let value = self.before(at).cloned();
        self.changes.insert(at + 1, back.change(value));
        Ok(self)
    }
}

#[cfg(test)]
mod tests;
