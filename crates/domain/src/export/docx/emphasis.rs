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
pub(super) fn paired(delims: &[Delim]) -> Vec<Delim> {
    let mut open: Vec<usize> = Vec::new();
    let mut used = vec![false; delims.len()];
    for (index, delim) in delims.iter().enumerate() {
        let opener = open.iter().rposition(|&at| {
            delims
                .get(at)
                .is_some_and(|other| other.mark == delim.mark && other.ch == delim.ch)
        });
        match opener {
            Some(position) => {
                let at = open.remove(position);
                open.truncate(position);
                for flag in [at, index] {
                    if let Some(flag) = used.get_mut(flag) {
                        *flag = true;
                    }
                }
            },
            None => open.push(index),
        }
    }
    delims
        .iter()
        .zip(used)
        .filter_map(|(delim, used)| used.then_some(*delim))
        .collect()
}
