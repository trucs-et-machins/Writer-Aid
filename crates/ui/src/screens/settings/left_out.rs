//! What the end of a re-key says about the files it had to leave out. Pure.

use wa_api::RekeyStatus;

/// What could not be brought along to the new vault: `None` when everything was; otherwise how
/// many of each, where their files are, and that removing the old folder checks them.
pub fn left_out_text(status: &RekeyStatus) -> Option<String> {
    let left = status.left_out;
    let parts: Vec<String> = [
        (left.pages, "page", "pages"),
        (status.skipped_images, "picture", "pictures"),
        (left.pins, "pin", "pins"),
        (left.other, "other detail", "other details"),
    ]
    .into_iter()
    .filter(|(count, _one, _many)| *count > 0)
    .map(|(count, one, many)| match count {
        1 => format!("one {one}"),
        count => format!("{count} {many}"),
    })
    .collect();
    let (last, before) = parts.split_last()?;
    let what = if before.is_empty() {
        last.clone()
    } else {
        format!("{} and {last}", before.join(", "))
    };
    let single = before.is_empty() && last.starts_with("one ");
    let were = if single { "it was" } else { "they were" };
    Some(format!(
        "{} could not be brought along to the new vault: {were} damaged or missing on this \
         device. Their copies, if any, stay in the old folder, and removing that folder checks \
         them first.",
        capital(&what)
    ))
}

/// `text` with its first letter in upper case.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|letter| letter.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

#[cfg(test)]
mod tests {
    use wa_api::{LeftOut, RekeyStatus};

    use super::left_out_text;

    fn text(images: u32, left_out: LeftOut) -> Option<String> {
        left_out_text(&RekeyStatus {
            skipped_images: images,
            left_out,
            ..RekeyStatus::default()
        })
    }

    #[test]
    fn nothing_left_out_says_nothing() {
        assert_eq!(text(0, LeftOut::default()), None);
    }

    #[test]
    fn one_kind_or_several_are_counted_and_the_old_folder_is_named() {
        let one = text(1, LeftOut::default()).unwrap_or_default();
        assert!(one.starts_with("One picture could not"), "{one}");
        assert!(one.contains("it was damaged"), "{one}");
        let all = LeftOut {
            pages: 1,
            pins: 2,
            other: 3,
        };
        let several = text(0, all).unwrap_or_default();
        assert!(
            several.starts_with("One page, 2 pins and 3 other details could not"),
            "{several}"
        );
        assert!(several.contains("they were damaged"), "{several}");
        assert!(several.contains("old folder"), "{several}");
    }
}
