//! The wording of removing the old folder.
//!
//! The images a removal would lose, their sizes, what a refusal says, and the pictures a re-key
//! left out. Pure; sizes are whole KB or one-decimal MB, rounded half up.

use wa_api::LostImage;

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

/// The headline of the lost-images dialog, for the pictures and pins it lists.
pub fn lost_headline(pictures: usize, pins: usize) -> String {
    let text = match (pictures > 0, pins > 0) {
        (true, true) => "Some pictures and pins cannot be brought over",
        (false, true) => "Some pins cannot be brought over",
        (true, false) => "Some pictures cannot be brought over",
        (false, false) => "Some pictures or pins cannot be brought over",
    };
    text.to_owned()
}

/// The rows the lost-images dialog lists: each picture on its own, then the pins together.
pub fn lost_lines(images: &[LostImage]) -> Vec<Line> {
    let mut lines: Vec<Line> = images
        .iter()
        .filter(|image| !image.pin)
        .map(|image| Line {
            title: picture_title(image.name.as_deref()),
            size: size_text(image.bytes),
        })
        .collect();
    let pins = images.iter().filter(|image| image.pin).count();
    if pins > 0 {
        lines.push(Line {
            title: pins_title(pins),
            size: None,
        });
    }
    lines
}

/// The count of pictures and of pins in a lost list.
pub fn counts(images: &[LostImage]) -> (usize, usize) {
    let pins = images.iter().filter(|image| image.pin).count();
    (images.len() - pins, pins)
}

/// A picture's name, or the words for a picture whose name cannot be read.
fn picture_title(name: Option<&str>) -> String {
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => NO_NAME.to_owned(),
    }
}

/// "A pin" for one, "N pins" for more.
fn pins_title(pins: usize) -> String {
    if pins == 1 {
        "A pin".to_owned()
    } else {
        format!("{pins} pins")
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

/// What a refused removal says: pictures or pins still being brought over. Nothing was removed,
/// and nothing here forces it.
pub fn not_copied_text(count: u32) -> String {
    let head = if count == 1 {
        "One picture or pin is still being brought over to the sync place.".to_owned()
    } else {
        format!("{count} pictures or pins are still being brought over to the sync place.")
    };
    format!("{head} Nothing was removed. Sync this device, then try again.")
}

/// What the end of a re-key says about pictures it could not bring along: none when there are
/// none; otherwise where their copies are and that removing the old folder checks them.
pub fn skipped_text(count: u32) -> Option<String> {
    let tail =
        "Their copies, if any, stay in the old folder, and removing that folder checks them first.";
    match count {
        0 => None,
        1 => Some(format!(
            "One picture could not be brought along to the new vault: it was damaged or missing on this device. {tail}"
        )),
        many => Some(format!(
            "{many} pictures could not be brought along to the new vault: they were damaged or missing on this device. {tail}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::LostImage;

    use super::{
        Line, counts, lost_headline, lost_lines, not_copied_text, size_text, skipped_text,
    };

    fn picture(name: Option<&str>, bytes: u64) -> LostImage {
        LostImage {
            id: "p".to_owned(),
            bytes,
            name: name.map(str::to_owned),
            pin: false,
        }
    }

    fn pin() -> LostImage {
        LostImage {
            id: "n".to_owned(),
            bytes: 0,
            name: None,
            pin: true,
        }
    }

    #[test]
    fn the_headline_names_what_is_in_the_list() {
        assert_eq!(lost_headline(1, 0), "Some pictures cannot be brought over");
        assert_eq!(lost_headline(0, 1), "Some pins cannot be brought over");
        assert_eq!(
            lost_headline(2, 1),
            "Some pictures and pins cannot be brought over"
        );
        assert_eq!(
            lost_headline(0, 0),
            "Some pictures or pins cannot be brought over"
        );
    }

    #[test]
    fn no_images_give_no_rows() {
        assert_eq!(lost_lines(&[]), Vec::<Line>::new());
        assert_eq!(counts(&[]), (0, 0));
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
        assert_eq!(counts(&[pin(), pin()]), (0, 2));
    }

    #[test]
    fn pictures_come_first_then_the_pins_together() {
        let lines = lost_lines(&[pin(), picture(Some("Map.png"), 10), pin()]);
        let titles: Vec<&str> = lines.iter().map(|line| line.title.as_str()).collect();
        assert_eq!(titles, ["Map.png", "2 pins"]);
        assert_eq!(counts(&[pin(), picture(None, 1), pin()]), (1, 2));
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
        assert!(not_copied_text(1).starts_with("One picture or pin is still"));
        assert!(not_copied_text(4).starts_with("4 pictures or pins are still"));
        assert!(not_copied_text(4).ends_with("Sync this device, then try again."));
    }

    #[test]
    fn skipped_pictures_are_named_only_when_there_are_some() {
        assert_eq!(skipped_text(0), None);
        let one = skipped_text(1).unwrap_or_default();
        assert!(
            one.starts_with("One picture could not be brought along"),
            "{one}"
        );
        let two = skipped_text(2).unwrap_or_default();
        assert!(
            two.starts_with("2 pictures could not be brought along"),
            "{two}"
        );
        assert!(two.contains("old folder"), "{two}");
    }
}
