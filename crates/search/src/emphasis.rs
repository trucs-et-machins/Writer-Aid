//! Emphasis markers on one line: `**bold**`, `~~struck~~`, `*italic*` and `_italic_`.
//! A pair goes; a marker with no partner stays as typed, and so does `snake_case`.

/// The markers, longest first so `**` is paired before `*`.
const MARKERS: [&str; 4] = ["**", "~~", "*", "_"];

/// `line` without its paired emphasis markers; every other character is kept.
pub(crate) fn unmarked(line: &str) -> String {
    if !line.contains(['*', '_', '~']) {
        return line.to_owned();
    }
    let mut taken = vec![false; line.len()];
    for marker in MARKERS {
        pair_up(line, marker, &mut taken);
    }
    line.char_indices()
        .filter(|(at, _)| !taken.get(*at).copied().unwrap_or(false))
        .map(|(_, ch)| ch)
        .collect()
}

/// Pairs up `marker` on `line` wherever both ends are still free, and marks them taken.
fn pair_up(line: &str, marker: &str, taken: &mut [bool]) {
    let mut from = 0;
    while let Some(open) = free_at(line, marker, from, taken) {
        let close = opener_ok(line, marker, open)
            .then(|| closing(line, marker, open + marker.len(), taken))
            .flatten();
        match close {
            Some(close) => {
                set(taken, open, marker.len());
                set(taken, close, marker.len());
                from = close + marker.len();
            },
            None => from = open + 1,
        }
    }
}

/// The next `marker` at or after `from` whose bytes are all free.
fn free_at(line: &str, marker: &str, from: usize, taken: &[bool]) -> Option<usize> {
    let mut at = from;
    loop {
        let found = at + line.get(at..)?.find(marker)?;
        if !taken.get(found..found + marker.len())?.contains(&true) {
            return Some(found);
        }
        at = found + 1;
    }
}

/// Whether the marker at `open` can open: text follows it and no word character glues it
/// to a preceding one (for `_`), nor is it part of a longer run of the same marker.
fn opener_ok(line: &str, marker: &str, open: usize) -> bool {
    let after = line
        .get(open + marker.len()..)
        .and_then(|text| text.chars().next());
    let before = line.get(..open).and_then(|text| text.chars().next_back());
    after.is_some_and(|c| !c.is_whitespace() && !marker.starts_with(c))
        && !before.is_some_and(|c| c == '\\' || marker.starts_with(c) || glued(marker, c))
}

/// The first marker at or after `inner` that can close, and is not empty content.
fn closing(line: &str, marker: &str, inner: usize, taken: &[bool]) -> Option<usize> {
    let mut from = inner;
    loop {
        let at = free_at(line, marker, from, taken)?;
        if at > inner && closer_ok(line, marker, at) {
            return Some(at);
        }
        from = at + 1;
    }
}

/// Whether the marker at `at` can close: text precedes it without a space, and nothing
/// glues it to the following text.
fn closer_ok(line: &str, marker: &str, at: usize) -> bool {
    let before = line.get(..at).and_then(|text| text.chars().next_back());
    let after = line
        .get(at + marker.len()..)
        .and_then(|text| text.chars().next());
    before.is_some_and(|c| !c.is_whitespace() && c != '\\' && !marker.starts_with(c))
        && !after.is_some_and(|c| marker.starts_with(c) || glued(marker, c))
}

/// For `_` only: a letter or digit next to the marker glues it to a word.
fn glued(marker: &str, c: char) -> bool {
    marker == "_" && c.is_alphanumeric()
}

fn set(taken: &mut [bool], at: usize, len: usize) {
    if let Some(slots) = taken.get_mut(at..at + len) {
        slots.fill(true);
    }
}
