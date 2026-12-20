//! `*italic*`, `**bold**` and `***both***`: which `*` and `_` runs open and close a pair.

/// What a delimiter switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// `*` or `_`.
    Italic,
    /// `**` or `__`.
    Bold,
    /// `***` or `___`.
    Both,
}

/// A run of `*` or `_` that may open or close emphasis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Delim {
    /// Byte offset of the first marker.
    pub(super) start: usize,
    /// How many markers.
    pub(super) len: usize,
    /// What it switches.
    pub(super) mark: Mark,
    ch: char,
}

/// Every run of one to three `*` or `_`; an `_` run inside a word is left out.
pub(super) fn delimiters(line: &str) -> Vec<Delim> {
    let mut found = Vec::new();
    let mut chars = line.char_indices().peekable();
    let mut before: Option<char> = None;
    while let Some((start, ch)) = chars.next() {
        if ch != '*' && ch != '_' {
            before = Some(ch);
            continue;
        }
        let mut len = 1;
        while chars.next_if(|(_, next)| *next == ch).is_some() {
            len += 1;
        }
        let after = chars.peek().map(|(_, next)| *next);
        let inside_word =
            before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric);
        let mark = match len {
            1 => Some(Mark::Italic),
            2 => Some(Mark::Bold),
            3 => Some(Mark::Both),
            _ => None,
        };
        if let Some(mark) = mark
            && !(ch == '_' && inside_word)
        {
            found.push(Delim {
                start,
                len,
                mark,
                ch,
            });
        }
        before = Some(ch);
    }
    found
}

/// The delimiters that open and close a pair, in order; the others are plain text.
///
/// A `***` run may close an open `**` and `*` together, and a `**` or `*` may close the
/// open `***` part of a run that then waits for its other half. A half pair that never
/// meets its other half is undone, so its markers stay as typed.
pub(super) fn paired(delims: &[Delim]) -> Vec<Delim> {
    let mut open: Vec<(usize, Mark)> = Vec::new();
    let mut pairing = Pairing::new(delims.len());
    for (index, delim) in delims.iter().enumerate() {
        if !pairing.close(&mut open, delims, index) {
            open.push((index, delim.mark));
        }
    }
    pairing.undo_unfinished();
    delims
        .iter()
        .zip(pairing.used)
        .filter_map(|(delim, used)| used.then_some(*delim))
        .collect()
}

/// Which delimiters take part in a pair, and which openers were fully closed.
struct Pairing {
    /// Delimiters taking part in a pair.
    used: Vec<bool>,
    /// Openers whose every part found a closer.
    finished: Vec<bool>,
    /// Each half pair: a `***` opener and the `**` or `*` closer that took one half.
    halves: Vec<(usize, usize)>,
}

impl Pairing {
    fn new(len: usize) -> Self {
        Self {
            used: vec![false; len],
            finished: vec![false; len],
            halves: Vec::new(),
        }
    }

    fn set(flags: &mut [bool], at: usize) {
        Self::put(flags, at, true);
    }

    fn clear(flags: &mut [bool], at: usize) {
        Self::put(flags, at, false);
    }

    fn put(flags: &mut [bool], at: usize, value: bool) {
        if let Some(flag) = flags.get_mut(at) {
            *flag = value;
        }
    }

    /// Tries to close open runs with `delims[index]`; `false` leaves it to open.
    fn close(&mut self, open: &mut Vec<(usize, Mark)>, delims: &[Delim], index: usize) -> bool {
        let Some(delim) = delims.get(index) else {
            return false;
        };
        if let Some(position) = find(open, delims, delim.ch, delim.mark) {
            let (at, _) = open.remove(position);
            open.truncate(position);
            self.finish(&[at, index]);
            return true;
        }
        match delim.mark {
            Mark::Bold | Mark::Italic => self.close_half(open, delims, index),
            Mark::Both => self.close_both(open, delims, index),
        }
    }

    /// A `**` or `*` closes one half of an open `***` run, which then waits for the rest.
    fn close_half(
        &mut self,
        open: &mut Vec<(usize, Mark)>,
        delims: &[Delim],
        index: usize,
    ) -> bool {
        let Some(delim) = delims.get(index) else {
            return false;
        };
        let Some(position) = find(open, delims, delim.ch, Mark::Both) else {
            return false;
        };
        let rest = if delim.mark == Mark::Bold {
            Mark::Italic
        } else {
            Mark::Bold
        };
        let Some(&(at, _)) = open.get(position) else {
            return false;
        };
        open.truncate(position + 1);
        if let Some(entry) = open.get_mut(position) {
            *entry = (at, rest);
        }
        Self::set(&mut self.used, at);
        Self::set(&mut self.used, index);
        self.halves.push((at, index));
        true
    }

    /// A `***` closes an open `**` and `*` together.
    fn close_both(
        &mut self,
        open: &mut Vec<(usize, Mark)>,
        delims: &[Delim],
        index: usize,
    ) -> bool {
        let Some(delim) = delims.get(index) else {
            return false;
        };
        let Some(bold) = find(open, delims, delim.ch, Mark::Bold) else {
            return false;
        };
        let Some(italic) = find(open, delims, delim.ch, Mark::Italic) else {
            return false;
        };
        let (Some(&(bold_at, _)), Some(&(italic_at, _))) = (open.get(bold), open.get(italic))
        else {
            return false;
        };
        open.truncate(bold.min(italic));
        self.finish(&[bold_at, italic_at, index]);
        true
    }

    /// Marks `runs` as taking part, and their openers as fully closed.
    fn finish(&mut self, runs: &[usize]) {
        for &at in runs {
            Self::set(&mut self.used, at);
        }
        for &at in runs.iter().take(runs.len().saturating_sub(1)) {
            Self::set(&mut self.finished, at);
        }
    }

    /// Clears the half pairs whose `***` never got its other half.
    fn undo_unfinished(&mut self) {
        for &(at, index) in &self.halves {
            if !self.finished.get(at).copied().unwrap_or(false) {
                Self::clear(&mut self.used, at);
                Self::clear(&mut self.used, index);
            }
        }
    }
}

/// The newest open run that still needs `mark` and uses the marker `ch`.
fn find(open: &[(usize, Mark)], delims: &[Delim], ch: char, mark: Mark) -> Option<usize> {
    open.iter().rposition(|&(at, pending)| {
        pending == mark && delims.get(at).is_some_and(|other| other.ch == ch)
    })
}

#[cfg(test)]
mod tests {
    use super::{delimiters, paired};

    #[test]
    fn three_markers_close_bold_and_italic_together() {
        assert_eq!(paired(&delimiters("**bold *italic***")).len(), 3, "closer");
        assert_eq!(paired(&delimiters("*a **b***")).len(), 3, "opened by ***");
        assert_eq!(paired(&delimiters("***a** b*")).len(), 3, "half a run");
        assert_eq!(paired(&delimiters("*a ***b")).len(), 0, "nothing to close");
    }

    #[test]
    fn a_half_run_that_never_closes_keeps_its_markers() {
        assert!(paired(&delimiters("***a** b")).is_empty(), "all literal");
    }
}
