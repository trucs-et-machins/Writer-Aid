//! A body as the book reads it: comments, links, sizes and Markdown marks dealt with, and
//! newlines turned into spaces. Search cuts its snippets from this text, so highlights match.

use wa_domain::{LinkTarget, PageId, find_links, strip_comments, strip_sizes};

use crate::emphasis::unmarked;

/// The title of a page by id, when the index knows it.
pub(crate) type TitleById<'a> = &'a dyn Fn(PageId) -> Option<String>;

/// The readable text of `body`. Comments are dropped, unless `keep_comments` shows their
/// words (without the markers) for a query that only they match.
pub(crate) fn render(body: &str, keep_comments: bool, titles: TitleById<'_>) -> String {
    let base = if keep_comments {
        body.replace("%%", "")
    } else {
        strip_comments(body)
    };
    let linked = link_text(&base, titles);
    let sized = if linked.contains('<') {
        strip_sizes(&linked)
    } else {
        linked
    };
    let mut out = String::with_capacity(sized.len());
    for line in sized.split('\n').filter_map(line_text) {
        for word in line.split_whitespace() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
        }
    }
    out
}

/// One line holding a `TK`, as the book reads it. A stray `%%` that would hide the `TK`
/// keeps the words around it.
pub fn readable_tk(line: &str, titles: &dyn Fn(PageId) -> Option<String>) -> String {
    let shown = render(line, false, titles);
    if shown.contains("TK") {
        shown
    } else {
        render(line, true, titles)
    }
}

/// `text` with each wiki link replaced by what it shows: its label, else the page's title
/// (by id) or the typed title. A link to an unknown id with no label shows nothing.
fn link_text(text: &str, titles: TitleById<'_>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for link in find_links(text) {
        out.push_str(text.get(from..link.start).unwrap_or_default());
        out.push_str(&link_shown(&link.target, link.label.as_deref(), titles));
        from = link.end;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

fn link_shown(target: &LinkTarget, label: Option<&str>, titles: TitleById<'_>) -> String {
    let fallback = match target {
        LinkTarget::Page(id) => titles(*id).unwrap_or_default(),
        LinkTarget::Title(title) => title.clone(),
    };
    label.map_or(fallback, str::to_owned)
}

/// One line as shown, or `None` when nothing of it is shown (a scene break or blank line).
fn line_text(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || matches!(trimmed, "* * *" | "***" | "---" | "⁂") {
        return None;
    }
    let shown = unmarked(without_block_mark(line));
    (!shown.trim().is_empty()).then_some(shown)
}

/// `line` without a leading heading mark (`#` to `######` and a space) or quote mark (`>`).
fn without_block_mark(line: &str) -> &str {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes)
        && let Some(rest) = line.get(hashes..).and_then(|text| text.strip_prefix(' '))
    {
        return rest;
    }
    match line.trim_start().strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}
