//! The refusals of a removal in the demo, by the address: `?rekey=lost|lost-many` refuse with
//! images lost for good, `?rekey=notcopied` with two still copying. The confirm with exactly
//! the ids shown removes the old folder.

use wa_api::{LostImage, LostKind, RemoveOldRefusal};

/// The address's `rekey=` value, empty when none.
pub(super) fn asked() -> String {
    let search = crate::start::search();
    crate::start::pairs(&search)
        .find(|(key, _value)| *key == "rekey")
        .map_or_else(String::new, |(_key, value)| value.to_owned())
}

/// The images a removal refuses for, by the address: `lost` and `lost-many` only.
fn lost_images(value: &str) -> Option<Vec<LostImage>> {
    let picture = |id: &str, bytes: u64, name: Option<&str>| LostImage {
        id: id.to_owned(),
        bytes,
        name: name.map(str::to_owned),
        older: false,
        kind: LostKind::Picture,
    };
    let pin = |id: &str| LostImage {
        id: id.to_owned(),
        bytes: 0,
        name: None,
        older: false,
        kind: LostKind::Pin,
    };
    match value {
        "lost" => Some(vec![picture("lost-1", 245_760, Some("Harbour sketch.png"))]),
        "lost-many" => Some(vec![
            picture("lost-2", 18_432, Some("Map of the cove.png")),
            picture("lost-3", 2_621_440, None),
            picture("lost-4", 1_048_576, Some("Chapter 3 margins.jpg")),
            pin("lost-5"),
            pin("lost-6"),
            pin("lost-7"),
            LostImage {
                kind: LostKind::Page,
                ..pin("lost-8")
            },
            LostImage {
                kind: LostKind::Page,
                older: true,
                ..pin("lost-9")
            },
        ]),
        _ => None,
    }
}

/// The refusal a removal gives by the address, unless the writer confirmed the list it named.
pub(super) fn refusal(confirmed: Option<&[String]>) -> Option<RemoveOldRefusal> {
    let value = asked();
    if value == "notcopied" {
        return Some(RemoveOldRefusal::NotCopied { count: 2 });
    }
    let images = lost_images(&value)?;
    let mut listed: Vec<&str> = images.iter().map(|image| image.id.as_str()).collect();
    listed.sort_unstable();
    let mut given: Vec<&str> = confirmed
        .unwrap_or_default()
        .iter()
        .map(String::as_str)
        .collect();
    given.sort_unstable();
    (given != listed).then_some(RemoveOldRefusal::LostImages { images })
}
