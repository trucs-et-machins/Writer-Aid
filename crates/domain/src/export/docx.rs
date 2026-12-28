//! The manuscript as a Word document in standard manuscript format (Shunn), for agents
//! and publishers: 12 pt, double-spaced, one-inch margins, chapters on new pages.
//!
//! A `.docx` is a zip of a few XML files; this module writes both itself (stored zip
//! entries, no compression) rather than adding a dependency.

mod body;
mod emphasis;
mod inline;
pub(crate) mod lines;
#[cfg(test)]
mod look_tests;
pub(crate) mod marks;
mod parts;
mod style;
mod text;
mod zip;

use std::collections::BTreeMap;

pub use self::style::{ManuscriptFont, ManuscriptStyle};
use super::compile::{Block, heading, manuscript_blocks};
use crate::ids::PageId;
use crate::page::Page;
use crate::words::count_words;

/// The manuscript under `root` as the bytes of a `.docx` file.
///
/// The first page holds the writer's name and contact, the rounded word count and the
/// title with its byline; later pages carry `Surname / KEYWORD / page`. Parts and chapters
/// start new pages, scenes are separated by a centred `#`, and `END` closes the text.
/// Comments are left out and links show their text. Markdown marks become Word formatting
/// (italic, bold, strikethrough, `<big>`/`<small>` sizes, `TK` highlighted yellow, headings
/// bold, quotes indented, lists with "•" or their number), never marker characters. The book
/// page's own text (a blurb, notes) is left out: the title page stands
/// for it. A trashed or missing `root` gives the first page and `END` only.
pub fn manuscript_docx(
    root: PageId,
    pages: &BTreeMap<PageId, Page>,
    style: &ManuscriptStyle,
) -> Vec<u8> {
    let title = heading(pages.get(&root).map_or("", |page| page.meta.title.as_str()));
    let mut blocks = manuscript_blocks(root, pages);
    if let [Block::Heading(1, _), Block::Text(_), ..] = blocks.as_slice() {
        blocks.remove(1);
    }
    let words = blocks
        .iter()
        .map(|block| match block {
            Block::Text(text) => count_words(text),
            Block::Heading(..) | Block::SceneBreak => 0,
        })
        .fold(0_u32, u32::saturating_add);
    let mut zip = zip::Zip::default();
    zip.add("[Content_Types].xml", parts::content_types().as_bytes());
    zip.add("_rels/.rels", parts::package_rels().as_bytes());
    zip.add(
        "word/document.xml",
        body::document(&title, words, &blocks, style).as_bytes(),
    );
    zip.add(
        "word/_rels/document.xml.rels",
        parts::document_rels().as_bytes(),
    );
    zip.add("word/styles.xml", parts::styles(style.font).as_bytes());
    zip.add(
        "word/header1.xml",
        parts::running_header(&style.header(&title)).as_bytes(),
    );
    zip.add("word/header2.xml", parts::first_header().as_bytes());
    zip.finish()
}

/// A file name for the manuscript: `Surname_Title.docx`, safe on every system.
pub fn manuscript_file_name(title: &str, style: &ManuscriptStyle) -> String {
    let surname = style.shown_name().split_whitespace().next_back();
    let words: Vec<String> = surname
        .into_iter()
        .chain(title.split_whitespace())
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-')
                .collect()
        })
        .filter(|word: &String| !word.is_empty())
        .collect();
    let stem: String = words.join("_").chars().take(80).collect();
    if stem.is_empty() {
        "Manuscript.docx".to_owned()
    } else {
        format!("{stem}.docx")
    }
}

#[cfg(test)]
mod tests {
    use super::{ManuscriptStyle, manuscript_file_name};

    #[test]
    fn file_names_are_tidy() {
        let style = ManuscriptStyle {
            name: "Ana Ruiz".into(),
            ..ManuscriptStyle::default()
        };
        assert_eq!(
            manuscript_file_name("The Salt: Road?", &style),
            "Ruiz_The_Salt_Road.docx",
            "named"
        );
        assert_eq!(
            manuscript_file_name(" ", &ManuscriptStyle::default()),
            "Manuscript.docx",
            "empty"
        );
    }
}
