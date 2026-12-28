//! What the hover card and the side panel say about a page, read from `page.get`: a summary,
//! the filled sheet fields, the start of the text and the pages it links with. Pure.
//!
//! Previews live in memory only, while the graph is on screen.

use wa_api::{PageView, TitleEntry};
use wa_domain::{FieldValue, LinkTarget, PageId, find_links};

use crate::screens::page::text::kind_name;
use crate::screens::wiki::text::{fact, plain_lines, snippet};

/// How much text the side panel shows, in characters.
const TEXT: usize = 700;

/// A page as the graph shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    /// Its title.
    pub title: String,
    /// Its kind, as a name ("Character").
    pub kind: String,
    /// Its synopsis, else the start of its text.
    pub summary: String,
    /// Filled sheet fields: label and value.
    pub fields: Vec<(String, String)>,
    /// The first paragraphs, cut at about `TEXT` characters.
    pub text: Vec<String>,
    /// Pages it links to or that link to it, each once.
    pub links: Vec<PageId>,
    /// Words in its text.
    pub words: u32,
}

/// The preview of a page.
pub fn preview(view: &PageView, titles: &[TitleEntry]) -> Preview {
    let page = &view.page;
    let synopsis = page.meta.synopsis.trim();
    let summary = if synopsis.is_empty() {
        snippet(&page.body, titles)
    } else {
        synopsis.to_owned()
    };
    let fields = view
        .template
        .iter()
        .flat_map(|spec| &spec.fields)
        .filter_map(|def| {
            let value = fact(
                &def.key,
                &page.meta.fields,
                &page.meta.field_changes,
                titles,
            )?;
            Some((def.label.clone(), value))
        })
        .collect();
    Preview {
        title: page.meta.title.clone(),
        kind: kind_name(page.meta.kind.as_str()),
        summary,
        fields,
        text: opening(&plain_lines(&page.body, titles)),
        links: links(view, titles),
        words: view.words,
    }
}

/// The first lines, until about `TEXT` characters; the last one cut at a word.
fn opening(lines: &[String]) -> Vec<String> {
    let mut left = TEXT;
    let mut out = Vec::new();
    for line in lines {
        let count = line.chars().count();
        if count <= left {
            out.push(line.clone());
            left -= count;
            continue;
        }
        let cut: String = line.chars().take(left).collect();
        let head = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
        if !head.is_empty() {
            out.push(format!("{}…", head.trim_end()));
        }
        break;
    }
    out
}

/// Pages linked from the text or the sheet, then pages linking here; each once, never itself.
fn links(view: &PageView, titles: &[TitleEntry]) -> Vec<PageId> {
    let page = &view.page;
    let by_title = |title: &str| {
        let wanted = title.trim().to_lowercase();
        titles
            .iter()
            .find(|t| t.title.to_lowercase() == wanted)
            .map(|t| t.id)
    };
    let from_text = find_links(&page.body)
        .into_iter()
        .filter_map(|link| match link.target {
            LinkTarget::Page(id) => Some(id),
            LinkTarget::Title(title) => by_title(&title),
        });
    let later = page.meta.field_changes.values().flatten();
    let later = later.filter_map(|change| change.value.as_ref());
    let values = page.meta.fields.values().chain(later);
    let from_sheet = values.flat_map(|value| match value {
        FieldValue::Link(id) => vec![*id],
        FieldValue::Links(ids) => ids.clone(),
        FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => Vec::new(),
    });
    let back = view.backlinks.iter().map(|b| b.from.id);
    let mut out: Vec<PageId> = Vec::new();
    for id in from_text.chain(from_sheet).chain(back) {
        if id != page.id && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::opening;

    #[test]
    fn the_opening_stops_near_the_limit_at_a_word() {
        let short = vec!["One line.".to_owned(), "Two.".to_owned()];
        assert_eq!(opening(&short), short, "all of a short text");
        let long = vec!["word ".repeat(200)];
        let cut = opening(&long);
        let first = cut.first().cloned().unwrap_or_default();
        assert!(first.ends_with("word…"), "cut at a word");
        assert!(first.chars().count() <= 701, "{}", first.chars().count());
        let many: Vec<String> = (0..50).map(|_| "x".repeat(100)).collect();
        assert_eq!(opening(&many).len(), 7, "seven full lines, then nothing");
    }
}
