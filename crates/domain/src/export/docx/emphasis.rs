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
/// open `***` part of a run that then waits for its other half.
pub(super) fn paired(delims: &[Delim]) -> Vec<Delim> {
    let mut open: Vec<(usize, Mark)> = Vec::new();
    let mut used = vec![false; delims.len()];
    for (index, delim) in delims.iter().enumerate() {
        match close(&mut open, delims, index) {
            Some(runs) => {
                for at in runs {
                    if let Some(flag) = used.get_mut(at) {
                        *flag = true;
                    }
                }
            },
            None => open.push((index, delim.mark)),
        }
    }
    delims
        .iter()
        .zip(used)
        .filter_map(|(delim, used)| used.then_some(*delim))
        .collect()
}

/// Closes open runs with `delims[index]` if a pair fits, returning every run that takes
/// part; `None` leaves the run to open.
fn close(open: &mut Vec<(usize, Mark)>, delims: &[Delim], index: usize) -> Option<Vec<usize>> {
    let delim = delims.get(index)?;
    if let Some(position) = find(open, delims, delim.ch, delim.mark) {
        let (at, _) = open.remove(position);
        open.truncate(position);
        return Some(vec![at, index]);
    }
    match delim.mark {
        Mark::Bold | Mark::Italic => {
            let position = find(open, delims, delim.ch, Mark::Both)?;
            let rest = if delim.mark == Mark::Bold {
                Mark::Italic
            } else {
                Mark::Bold
            };
            let (at, _) = *open.get(position)?;
            open.truncate(position + 1);
            if let Some(entry) = open.last_mut() {
                *entry = (at, rest);
            }
            Some(vec![at, index])
        },
        Mark::Both => {
            let bold = find(open, delims, delim.ch, Mark::Bold)?;
            let italic = find(open, delims, delim.ch, Mark::Italic)?;
            let (bold_at, _) = *open.get(bold)?;
            let (italic_at, _) = *open.get(italic)?;
            open.truncate(bold.min(italic));
            Some(vec![bold_at, italic_at, index])
        },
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
}
