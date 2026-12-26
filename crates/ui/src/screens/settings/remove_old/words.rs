//! The wording of removing the old folder.
//!
//! What a removal would lose, picture sizes, and what a refusal says. Pure; sizes are whole KB or one-decimal MB, rounded half up.

use wa_api::{LostImage, LostKind};

const KB: u64 = 1024;
const MB: u64 = 1024 * 1024;
/// Below this many bytes a size is shown in KB.
const KB_LIMIT: u64 = 1_000_000;
const NO_NAME: &str = "Picture without a readable name";

/// One row of the lost list: a picture's name, or the pins counted together, with its size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The name, "A pin", "3 pins" or "Picture without a readable name".
    pub title: String,
    /// The size, when there are stored bytes to size.
    pub size: Option<String>,
}

/// The headline of the lost dialog, for what it lists.
pub fn lost_headline(lost: &[LostImage]) -> String {
    let has = |kind: LostKind| lost.iter().any(|it| it.kind == kind);
    let names = [
        (LostKind::Page, "pages"),
        (LostKind::Picture, "pictures"),
        (LostKind::Pin, "pins"),
        (LostKind::Other, "other details"),
    ];
    let found: Vec<&str> = names
        .into_iter()
        .filter(|(kind, _name)| has(*kind))
        .map(|(_kind, name)| name)
        .collect();
    let what = match found.split_last() {
        None => "pages, pictures or pins".to_owned(),
        Some((only, [])) => (*only).to_owned(),
        Some((end, before)) => format!("{} and {end}", before.join(", ")),
    };
    format!("Some {what} cannot be brought over")
}

/// The rows the lost dialog lists: the pages together, each picture on its own, then the pins,
/// the other details, and what only comes back in an older version.
pub fn lost_lines(lost: &[LostImage]) -> Vec<Line> {
    let many = |kind: LostKind, older: bool, one: &str, more: &str| {
        let alike = |it: &&LostImage| it.kind == kind && it.older == older;
        let title = match lost.iter().filter(alike).count() {
            0 => None,
            1 => Some(one.to_owned()),
            count => Some(format!("{count} {more}")),
        };
        title.map(|title| Line { title, size: None })
    };
    let pictures = lost
        .iter()
        .filter(|it| it.kind == LostKind::Picture)
        .map(|image| Line {
            title: picture_title(image.name.as_deref()),
            size: size_text(image.bytes),
        });
    let (page, other) = (LostKind::Page, LostKind::Other);
    let read = many(
        page,
        false,
        "A page that cannot be read",
        "pages that cannot be read",
    );
    let rest = [
        many(LostKind::Pin, false, "A pin", "pins"),
        many(
            other,
            false,
            "An older version, mark or other detail",
            "older versions, marks or other details",
        ),
        many(
            page,
            true,
            "The latest text of a page: an older one comes back",
            "pages' latest text: older ones come back",
        ),
        many(
            other,
            true,
            "The latest state of a mark or other detail: an older one comes back",
            "marks' or other details' latest state: older ones come back",
        ),
    ];
    let rest = rest.into_iter().flatten();
    read.into_iter().chain(pictures).chain(rest).collect()
}

/// A picture's name, or the words for a picture whose name cannot be read.
fn picture_title(name: Option<&str>) -> String {
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => NO_NAME.to_owned(),
    }
}

/// A size in KB or MB, or nothing when there are no bytes here (0).
pub fn size_text(bytes: u64) -> Option<String> {
    if bytes == 0 {
        return None;
    }
    if bytes < KB_LIMIT {
        let kb = ((bytes + KB / 2) / KB).max(1);
        return Some(format!("{kb} KB"));
    }
    let tenths = (bytes * 10 + MB / 2) / MB;
    Some(format!("{}.{} MB", tenths / 10, tenths % 10))
}

/// What a refused removal says: pages, pictures or pins still being brought over. Nothing was removed,
/// and nothing here forces it.
pub fn not_copied_text(count: u32) -> String {
    let head = if count == 1 {
        "One page, picture or pin is still being brought over to the sync place.".to_owned()
    } else {
        format!("{count} pages, pictures or pins are still being brought over to the sync place.")
    };
    format!("{head} Nothing was removed. Sync this device, then try again.")
}

#[cfg(test)]
mod tests {
    use wa_api::{LostImage, LostKind};

    use super::{Line, lost_headline, lost_lines, not_copied_text, size_text};

    fn picture(name: Option<&str>, bytes: u64) -> LostImage {
        LostImage {
            id: "p".to_owned(),
            bytes,
            name: name.map(str::to_owned),
            older: false,
            kind: LostKind::Picture,
        }
    }

    fn of(kind: LostKind) -> LostImage {
        LostImage {
            kind,
            ..picture(None, 0)
        }
    }

    fn pin() -> LostImage {
        of(LostKind::Pin)
    }

    #[test]
    fn the_headline_names_what_is_in_the_list() {
        let headline = |lost: &[LostImage]| lost_headline(lost);
        assert_eq!(
            headline(&[picture(None, 1)]),
            "Some pictures cannot be brought over"
        );
        assert_eq!(headline(&[pin()]), "Some pins cannot be brought over");
        assert_eq!(
            headline(&[pin(), picture(None, 1)]),
            "Some pictures and pins cannot be brought over"
        );
        assert_eq!(
            headline(&[pin(), of(LostKind::Other), of(LostKind::Page)]),
            "Some pages, pins and other details cannot be brought over"
        );
        assert_eq!(
            headline(&[]),
            "Some pages, pictures or pins cannot be brought over"
        );
    }

    #[test]
    fn pages_come_first_and_other_details_last_each_counted_together() {
        let lost = [
            of(LostKind::Other),
            pin(),
            of(LostKind::Page),
            of(LostKind::Page),
        ];
        let titles: Vec<String> = lost_lines(&lost).into_iter().map(|l| l.title).collect();
        assert_eq!(
            titles,
            [
                "2 pages that cannot be read",
                "A pin",
                "An older version, mark or other detail"
            ]
        );
    }

    #[test]
    fn a_page_that_comes_back_in_an_older_version_says_so() {
        let page = LostImage {
            older: true,
            ..of(LostKind::Page)
        };
        let lines = lost_lines(&[page.clone(), of(LostKind::Page)]);
        assert_eq!(lines[0].title, "A page that cannot be read");
        assert_eq!(
            lines[1].title,
            "The latest text of a page: an older one comes back"
        );
        assert_eq!(
            lost_lines(&[page.clone(), page])[0].title,
            "2 pages' latest text: older ones come back"
        );
    }

    #[test]
    fn no_images_give_no_rows() {
        assert_eq!(lost_lines(&[]), Vec::<Line>::new());
    }

    #[test]
    fn one_picture_is_one_row_with_its_name_and_size() {
        let lines = lost_lines(&[picture(Some("Harbour sketch.png"), 245_760)]);
        assert_eq!(
            lines,
            vec![Line {
                title: "Harbour sketch.png".to_owned(),
                size: Some("240 KB".to_owned()),
            }]
        );
    }

    #[test]
    fn a_picture_without_a_readable_name_says_so() {
        for name in [None, Some(""), Some("   ")] {
            let lines = lost_lines(&[picture(name, 0)]);
            assert_eq!(lines[0].title, "Picture without a readable name");
            assert_eq!(lines[0].size, None, "no bytes here, no size");
        }
    }

    #[test]
    fn pins_are_one_row_counted_together() {
        assert_eq!(lost_lines(&[pin()])[0].title, "A pin");
        let lines = lost_lines(&[pin(), pin(), pin()]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].title, "3 pins");
    }

    #[test]
    fn pictures_come_first_then_the_pins_together() {
        let lines = lost_lines(&[pin(), picture(Some("Map.png"), 10), pin()]);
        let titles: Vec<&str> = lines.iter().map(|line| line.title.as_str()).collect();
        assert_eq!(titles, ["Map.png", "2 pins"]);
    }

    #[test]
    fn sizes_are_kilobytes_then_megabytes() {
        assert_eq!(size_text(0), None);
        assert_eq!(size_text(1), Some("1 KB".to_owned()));
        assert_eq!(size_text(1536), Some("2 KB".to_owned()));
        assert_eq!(size_text(999_999), Some("977 KB".to_owned()));
        assert_eq!(size_text(1_000_000), Some("1.0 MB".to_owned()));
        assert_eq!(size_text(2_621_440), Some("2.5 MB".to_owned()));
        assert_eq!(size_text(16_777_216), Some("16.0 MB".to_owned()));
    }

    #[test]
    fn not_copied_counts_one_or_many() {
        assert!(not_copied_text(1).starts_with("One page, picture or pin is still"));
        assert!(not_copied_text(4).starts_with("4 pages, pictures or pins are still"));
        assert!(not_copied_text(4).ends_with("Sync this device, then try again."));
    }
}
