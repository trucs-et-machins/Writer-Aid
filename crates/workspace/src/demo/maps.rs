//! The demo's maps: pages of kind `map` with their pins and picture facts, with stable ids.

use serde::Deserialize;
use wa_api::{ApiError, PictureState};
use wa_domain::{Extra, MapSpec, Page, PageMeta, Pin, Timestamp, builtin};

use super::fixture::FIXTURE;
use super::{Demo, demo_page_id, stable_id};
use crate::pictures::PictureFact;
use crate::state::{blank_meta, kind_key};

#[derive(Deserialize)]
struct Fixture {
    maps: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    key: String,
    title: String,
    image: Image,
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
}

/// Adds the demo's maps, their pins and picture facts to `demo`.
pub(super) fn add(demo: &mut Demo, now: Timestamp) -> Result<(), ApiError> {
    let fixture: Fixture = serde_json::from_str(FIXTURE)
        .map_err(|_err| ApiError::Invalid("demo fixture: bad maps".to_owned()))?;
    for entry in fixture.maps {
        let image = stable_id(&format!("image:{}", entry.image.key));
        demo.pictures.push((
            image,
            PictureFact {
                state: PictureState::Here,
                width: entry.image.width,
                height: entry.image.height,
            },
        ));
        let id = demo_page_id(&entry.key);
        let meta = PageMeta {
            map: Some(MapSpec {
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
        demo.pins.extend(entry.pins.into_iter().map(|pin| Pin {
            id: stable_id(&format!("pin:{}", pin.key)),
            map: id,
            page: demo_page_id(&pin.page),
            x: pin.x,
            y: pin.y,
            label: pin.label,
            conflict: false,
            created: now,
            updated: now,
            extra: Extra::new(),
        }));
    }
    Ok(())
}
