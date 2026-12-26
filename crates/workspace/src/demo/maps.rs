//! The demo's maps: pages of kind `map` with their pins and picture facts, with stable ids.

use serde::Deserialize;
use wa_api::{ApiError, PictureState};
use wa_domain::{Extra, ImageId, MapSpec, Page, PageId, PageMeta, Pin, PinId, Timestamp, builtin};

use super::fixture::FIXTURE;
use super::{Demo, demo_image_id, demo_page_id, stable_id};
use crate::pictures::PictureFact;
use crate::state::{blank_meta, kind_key};

#[derive(Deserialize)]
struct Fixture {
    maps: Vec<Entry>,
    /// Pictures no map shows yet: the demo swaps one in when a picture is changed.
    #[serde(default)]
    spare_pictures: Vec<Image>,
}

#[derive(Deserialize)]
struct Entry {
    key: String,
    title: String,
    image: Option<Image>,
    pins: Vec<PinEntry>,
}

#[derive(Deserialize)]
struct Image {
    key: String,
    width: u32,
    height: u32,
}

#[derive(Deserialize)]
struct PinEntry {
    key: String,
    page: String,
    x: u16,
    y: u16,
    label: String,
    /// Makes the pin a conflict copy of the pin with this key.
    #[serde(default)]
    of: Option<String>,
}

/// Adds the demo's maps, their pins and picture facts to `demo`.
pub(super) fn add(demo: &mut Demo, now: Timestamp) -> Result<(), ApiError> {
    let fixture: Fixture = serde_json::from_str(FIXTURE)
        .map_err(|_err| ApiError::Invalid("demo fixture: bad maps".to_owned()))?;
    for image in &fixture.spare_pictures {
        add_picture(demo, image);
    }
    for entry in fixture.maps {
        let image = entry.image.map(|image| add_picture(demo, &image));
        let id = demo_page_id(&entry.key);
        let meta = PageMeta {
            map: image.map(|image| MapSpec {
                image: Some(image),
                extra: Extra::new(),
            }),
            ..blank_meta(kind_key(builtin::MAP)?, entry.title, now)
        };
        demo.pages.push(Page {
            id,
            meta,
            body: String::new(),
            extra: Extra::new(),
        });
        demo.pins
            .extend(entry.pins.into_iter().map(|entry| pin(entry, id, now)));
    }
    Ok(())
}

/// Lists the picture `image` as here, and answers its id.
fn add_picture(demo: &mut Demo, image: &Image) -> ImageId {
    let id = demo_image_id(&image.key);
    let fact = PictureFact {
        state: PictureState::Here,
        width: image.width,
        height: image.height,
    };
    demo.pictures.push((id, fact));
    id
}

/// The pin of `entry` on the map `map`.
fn pin(entry: PinEntry, map: PageId, now: Timestamp) -> Pin {
    let of: Option<PinId> = entry.of.map(|key| stable_id(&format!("pin:{key}")));
    Pin {
        id: stable_id(&format!("pin:{}", entry.key)),
        map,
        page: demo_page_id(&entry.page),
        x: entry.x,
        y: entry.y,
        label: entry.label,
        conflict: of.is_some(),
        of,
        created: now,
        updated: now,
        extra: Extra::new(),
    }
}
