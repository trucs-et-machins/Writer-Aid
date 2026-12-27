//! The export gate: the check comes first, and when something is left out the write waits for
//! the writer's yes. Without anything left out the write goes out at once.

use wa_api::ExportToFolder;
use wa_domain::ExportScope;

/// A write that may go out now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    /// The folder the backup goes to.
    pub path: String,
    /// What it covers.
    pub scope: ExportScope,
    /// Pins the backup holds, said after the write.
    pub pins: u32,
}

impl Write {
    /// The call that does this write.
    pub fn call(self) -> ExportToFolder {
        ExportToFolder {
            path: self.path,
            scope: self.scope,
        }
    }
}

/// The export waiting for the writer's answer, if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Export {
    waiting: Option<(Write, String)>,
}

impl Export {
    /// Takes the check: the write goes out at once when `warning` is `None`; otherwise it waits,
    /// and `warning` is what the writer reads.
    pub fn checked(&mut self, write: Write, warning: Option<String>) -> Option<Write> {
        match warning {
            None => Some(write),
            Some(words) => {
                self.waiting = Some((write, words));
                None
            },
        }
    }

    /// The text of the waiting question, if a write waits.
    pub fn words(&self) -> Option<&str> {
        self.waiting.as_ref().map(|(_, words)| words.as_str())
    }

    /// The writer's yes: the waiting write, once.
    pub fn confirm(&mut self) -> Option<Write> {
        self.waiting.take().map(|(write, _)| write)
    }

    /// The writer's Cancel: nothing is written.
    pub fn cancel(&mut self) {
        self.waiting = None;
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::ExportScope;

    use super::{Export, Write};

    fn write() -> Write {
        Write {
            pins: 0,
            path: "/chosen".to_owned(),
            scope: ExportScope::Vault,
        }
    }

    #[test]
    fn nothing_left_out_writes_at_once() {
        let mut gate = Export::default();
        assert_eq!(gate.checked(write(), None), Some(write()));
        assert_eq!(gate.words(), None, "no question");
    }

    #[test]
    fn something_left_out_waits_for_the_yes_and_writes_nothing_before_it() {
        let mut gate = Export::default();
        assert_eq!(
            gate.checked(write(), Some("1 map picture.".to_owned())),
            None
        );
        assert_eq!(gate.words(), Some("1 map picture."));
        assert_eq!(gate.confirm(), Some(write()), "the yes releases the write");
        assert_eq!(gate.confirm(), None, "only once");
    }

    #[test]
    fn cancel_writes_nothing() {
        let mut gate = Export::default();
        gate.checked(write(), Some("1 map picture.".to_owned()));
        gate.cancel();
        assert_eq!(gate.words(), None);
        assert_eq!(gate.confirm(), None, "no write after a cancel");
    }
}
