//! The interview's questions, and where the writer is among them.

use std::collections::BTreeSet;

use wa_domain::{Behavior, FieldKey, FieldType, TemplateSpec};

use super::prompts::{Lang, prompt};

/// One sheet field asked as a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Where the answer is stored.
    pub key: FieldKey,
    /// The field's name, shown above the question.
    pub label: String,
    /// The question itself.
    pub prompt: String,
    /// What the field holds.
    pub ty: FieldType,
    /// The field's hint, shown in the empty input.
    pub help: String,
}

/// Whether pages of this template can be interviewed: a story-bible kind with fields.
pub fn can_interview(spec: &TemplateSpec) -> bool {
    spec.behavior == Behavior::Bible && !spec.fields.is_empty()
}

/// The questions for the page called `name`, one per field, in the template's order.
pub fn questions(spec: &TemplateSpec, name: &str, lang: Lang) -> Vec<Question> {
    if !can_interview(spec) {
        return Vec::new();
    }
    spec.fields
        .iter()
        .map(|def| Question {
            key: def.key.clone(),
            label: def.label.clone(),
            prompt: prompt(def.key.as_str(), &def.label, name, lang),
            ty: def.ty.clone(),
            help: def.help.clone(),
        })
        .collect()
}

/// Where the interview stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Asking question `n` (from 0).
    Asking(usize),
    /// Every question has been seen.
    Done,
}

/// Moving through `len` questions: next, skip, back, or straight to one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Walk {
    len: usize,
    step: Step,
    skipped: BTreeSet<usize>,
}

impl Walk {
    /// At the first question, or done if there is none.
    pub const fn new(len: usize) -> Self {
        let step = if len == 0 {
            Step::Done
        } else {
            Step::Asking(0)
        };
        Self {
            len,
            step,
            skipped: BTreeSet::new(),
        }
    }

    /// As a link asked: `?step=3` at the third question, `?step=done` at the end.
    pub fn starting(len: usize, asked: Option<&str>) -> Self {
        let mut walk = Self::new(len);
        match asked {
            Some("done") => walk.step = Step::Done,
            Some(number) => {
                if let Some(at) = number.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) {
                    walk.go(at);
                }
            },
            None => {},
        }
        walk
    }

    /// Where it stands.
    pub const fn step(&self) -> Step {
        self.step
    }

    /// How many questions there are.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether there are no questions.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The questions passed over with Skip and not answered since, in order.
    pub fn skipped(&self) -> Vec<usize> {
        self.skipped.iter().copied().collect()
    }

    /// Answered: on to the next question, or done after the last.
    pub fn next(&mut self) {
        if let Step::Asking(at) = self.step {
            self.skipped.remove(&at);
            self.forward(at);
        }
    }

    /// Passed over: remembered as skipped, then on as with [`Walk::next`].
    pub fn skip(&mut self) {
        if let Step::Asking(at) = self.step {
            self.skipped.insert(at);
            self.forward(at);
        }
    }

    /// The question before; from the end, the last one. Stays on the first.
    pub const fn back(&mut self) {
        self.step = match self.step {
            Step::Asking(at) => Step::Asking(at.saturating_sub(1)),
            Step::Done if self.len > 0 => Step::Asking(self.len - 1),
            Step::Done => Step::Done,
        };
    }

    /// Straight to question `at`, if there is one.
    pub const fn go(&mut self, at: usize) {
        if at < self.len {
            self.step = Step::Asking(at);
        }
    }

    /// Back to the first question, nothing skipped.
    pub fn restart(&mut self) {
        *self = Self::new(self.len);
    }

    /// "3 of 9" for the question on screen.
    pub fn counter(&self) -> String {
        match self.step {
            Step::Asking(at) => format!("{} of {}", at + 1, self.len),
            Step::Done => format!("{0} of {0}", self.len),
        }
    }

    /// How far along, from 0 to 1, as the counter says: "3 of 9" is a third.
    pub fn fraction(&self) -> f64 {
        let passed = match self.step {
            Step::Asking(at) => at + 1,
            Step::Done => self.len,
        };
        if self.len == 0 {
            1.0
        } else {
            f64::from(u32::try_from(passed).unwrap_or(u32::MAX))
                / f64::from(u32::try_from(self.len).unwrap_or(u32::MAX))
        }
    }

    const fn forward(&mut self, at: usize) {
        self.step = if at + 1 < self.len {
            Step::Asking(at + 1)
        } else {
            Step::Done
        };
    }
}

#[cfg(test)]
mod tests;
