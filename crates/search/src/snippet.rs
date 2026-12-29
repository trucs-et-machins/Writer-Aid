//! Excerpt of a body around the first query hit, cut from its readable text.

use crate::norm::{Span, to_u32};
use crate::plain::{TitleById, render};
use crate::words::words;

const WIDTH: usize = 120;
const LEAD: usize = 40;
const ELLIPSIS: char = '…';

fn is_hit(key: &str, query: &[String]) -> bool {
    query.iter().enumerate().any(|(i, q)| {
        if i + 1 == query.len() {
            key.starts_with(q.as_str())
        } else {
            key == q
        }
    })
}

fn blank(chars: &[(usize, char)], at: usize) -> bool {
    chars.get(at).is_some_and(|c| c.1.is_whitespace())
}

fn window(chars: &[(usize, char)], first: usize, last: usize) -> (usize, usize) {
    let mut start = first.saturating_sub(LEAD);
    let mut end = start.saturating_add(WIDTH).min(chars.len());
    while start > 0 && start < first && !blank(chars, start - 1) {
        start += 1;
    }
    while end < chars.len() && end > last && !blank(chars, end) {
        end -= 1;
    }
    (start, end.max(last.min(chars.len())))
}

fn char_at(chars: &[(usize, char)], byte: usize) -> usize {
    chars.partition_point(|c| c.0 < byte)
}

/// Byte spans of the words of `text` that match the query.
fn hits(text: &str, query: &[String]) -> Vec<(usize, usize)> {
    words(text)
        .filter(|w| is_hit(&w.2, query))
        .map(|w| (w.0, w.1))
        .collect()
}

/// Snippet text and hit ranges inside it. Words of `%%comments%%` are used only when the
/// query matches nothing else; the excerpt is cut from the text as the book shows it.
pub(crate) fn build(body: &str, query: &[String], titles: TitleById<'_>) -> (String, Vec<Span>) {
    let main = render(body, false, titles);
    if hits(&main, query).is_empty() && body.contains("%%") {
        let with_comments = render(body, true, titles);
        if !hits(&with_comments, query).is_empty() {
            return cut(&with_comments, query);
        }
    }
    cut(&main, query)
}

/// The window of at most 120 characters around the first hit of `text`, with ellipses.
fn cut(text: &str, query: &[String]) -> (String, Vec<Span>) {
    let found = hits(text, query);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let (first, last) = found
        .first()
        .map_or((0, 0), |h| (char_at(&chars, h.0), char_at(&chars, h.1)));
    let (s, e) = window(&chars, first, last);
    let from = chars.get(s).map_or(text.len(), |c| c.0);
    let to = chars.get(e).map_or(text.len(), |c| c.0);
    let raw = text.get(from..to).unwrap_or_default();
    let seg = raw.trim();
    let seg_start = from + (raw.len() - raw.trim_start().len());
    let seg_end = seg_start + seg.len();
    let cut_left = text.get(..seg_start).is_some_and(|p| !p.trim().is_empty());
    let cut_right = text.get(seg_end..).is_some_and(|p| !p.trim().is_empty());
    let shift = if cut_left { ELLIPSIS.len_utf8() } else { 0 };
    let ranges = found
        .iter()
        .filter(|h| h.0 >= seg_start && h.1 <= seg_end)
        .map(|h| {
            (
                to_u32(h.0 - seg_start + shift),
                to_u32(h.1 - seg_start + shift),
            )
        })
        .collect();
    let mut out = String::with_capacity(seg.len() + 6);
    if cut_left {
        out.push(ELLIPSIS);
    }
    out.push_str(seg);
    if cut_right {
        out.push(ELLIPSIS);
    }
    (out, ranges)
}
