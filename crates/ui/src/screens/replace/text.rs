//! What the replace screen says.

use wa_api::{
    ReplaceSpot, ReplaceUndone, Replaced, SkipReason, SkippedPage, SpotDoubt, SpotHint, SpotPlace,
};

use crate::screens::search::kit::count;

/// Added when a mark did not follow its passage.
const MARKS: &str = " Some reading marks could not follow: look at them in Marks.";

/// "14 places on 6 pages".
pub fn summary(places: usize, pages: usize, more: bool) -> String {
    let all = format!(
        "{} on {}",
        count(places, "place", "places"),
        count(pages, "page", "pages")
    );
    if more {
        format!("The first {all}. Replace these, then look again for the rest.")
    } else {
        all
    }
}

/// The button: "Replace 12 on 5 pages".
pub fn button((places, pages): (usize, usize), removes: bool) -> String {
    let verb = if removes { "Remove" } else { "Replace" };
    if places == 0 {
        return "Nothing ticked".to_owned();
    }
    format!("{verb} {places} on {}", count(pages, "page", "pages"))
}

/// Where a place is, unless it is plain text.
pub fn place(spot: &ReplaceSpot) -> Option<String> {
    match &spot.at.place {
        _ if spot.comment => Some("Comment".to_owned()),
        SpotPlace::Text => None,
        SpotPlace::Title => Some("Title".to_owned()),
        SpotPlace::Synopsis => Some("Synopsis".to_owned()),
        SpotPlace::Field(key) | SpotPlace::Change(key, _) => Some(
            spot.label
                .clone()
                .unwrap_or_else(|| key.as_str().to_owned()),
        ),
    }
}

/// Why a place starts unticked.
pub const fn doubt(doubt: SpotDoubt) -> &'static str {
    match doubt {
        SpotDoubt::Compound => "Part of a longer word",
        SpotDoubt::Lowercase => "No capital",
        SpotDoubt::LinkedTitle => "Links use this title",
        SpotDoubt::AlreadyNew => "Already the new words",
    }
}

/// What to look at in a place.
pub const fn hint(hint: SpotHint) -> &'static str {
    match hint {
        SpotHint::Elision => "Check d’ or de, l’ or le",
        SpotHint::Possessive => "Check the apostrophe",
    }
}

/// How many ticked places may read wrong, and what to do.
pub fn wrong_line(places: usize) -> Option<String> {
    (places > 0).then(|| {
        format!(
            "{} may read wrong with the new words, such as d’ before a consonant. They are marked “Check”: untick them, or fix them afterwards with a second replacement.",
            count(places, "place", "places")
        )
    })
}

/// Pages of the wiki called this.
pub const fn named_line(pages: usize) -> &'static str {
    if pages == 1 {
        "These words are also the name of a page. Its title and other names stay as they are: open it to rename it."
    } else {
        "These words are also in the names of these pages. Their titles and other names stay as they are: open one to rename it."
    }
}

/// Links that follow the title of a page.
pub fn follow_line(links: u32) -> Option<String> {
    match links {
        0 => None,
        1 => Some("One link here shows that title, and changes with it.".to_owned()),
        n => Some(format!(
            "{n} links here show such a title, and change with it."
        )),
    }
}

/// Conflict copies left out.
pub fn copies_line(copies: u32) -> Option<String> {
    let pages = usize::try_from(copies).unwrap_or(usize::MAX);
    (copies > 0).then(|| {
        format!(
            "{} with these words left out. Settle them first if they should change too.",
            count(pages, "conflict copy", "conflict copies")
        )
    })
}

fn some(number: u32, one: &str, many: &str) -> String {
    count(usize::try_from(number).unwrap_or(usize::MAX), one, many)
}

/// What a replacement did.
pub fn replaced(done: &Replaced) -> String {
    if done.pages == 0 {
        return "Nothing was changed.".to_owned();
    }
    let marks = if done.marks_behind { MARKS } else { "" };
    format!(
        "Changed {} on {}.{marks}",
        some(done.spots, "place", "places"),
        some(done.pages, "page", "pages")
    )
}

/// What an undo did.
pub fn undone(done: &ReplaceUndone) -> String {
    if done.pages == 0 {
        return "Nothing was taken back.".to_owned();
    }
    let marks = if done.marks_behind { MARKS } else { "" };
    format!(
        "{} back as before.{marks}",
        some(done.pages, "page", "pages")
    )
}

/// The line above the pages left as they are.
pub fn left(pages: &[SkippedPage], undoing: bool) -> String {
    if !undoing {
        return format!(
            "{} left alone:",
            count(pages.len(), "page was", "pages were")
        );
    }
    if pages.iter().any(|page| page.why == SkipReason::NotSaved) {
        return "Some pages could not be saved: check the free space, then undo again.".to_owned();
    }
    match pages.len() {
        1 => "1 page stays as it is now: it changed since. Its snapshots have the text before."
            .to_owned(),
        many => format!(
            "{many} pages stay as they are now: they changed since. Their snapshots have the text before."
        ),
    }
}

/// Why a page was left as it is.
pub const fn why(reason: SkipReason) -> &'static str {
    match reason {
        SkipReason::Changed => "changed meanwhile",
        SkipReason::Gone => "in the trash or deleted",
        SkipReason::Markup => "the new words would break a comment or a link",
        SkipReason::NotSaved => "could not be saved; check the free space",
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{ReplaceUndone, Replaced};

    use super::{button, left, replaced, summary, undone};

    #[test]
    fn counts_read_naturally() {
        assert_eq!(summary(1, 1, false), "1 place on 1 page");
        assert_eq!(button((12, 5), false), "Replace 12 on 5 pages");
        assert_eq!(button((1, 1), true), "Remove 1 on 1 page");
        assert_eq!(button((0, 0), false), "Nothing ticked");
        assert_eq!(left(&[], false), "No pages were left alone:");
    }

    #[test]
    fn what_happened_is_said() {
        let done = Replaced {
            pages: 2,
            spots: 3,
            marks_behind: true,
            ..Replaced::default()
        };
        assert!(replaced(&done).starts_with("Changed 3 places on 2 pages. Some"));
        assert_eq!(replaced(&Replaced::default()), "Nothing was changed.");
        assert_eq!(undone(&ReplaceUndone::default()), "Nothing was taken back.");
    }
}
