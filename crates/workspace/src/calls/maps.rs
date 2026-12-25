//! The map calls (ADR 0029). A map is a live page of kind `map`, with or without a picture;
//! the picture's state and size come from the app (see `pictures.rs`).

use wa_api::{ApiError, MapPicture, MapSummary, MapView, PictureState, PinView};
use wa_domain::{Extra, ImageId, MapSpec, Page, PageId, Pin, builtin};

use crate::ctx::Ctx;
use crate::pins::{page_gone, shown};
use crate::state::State;
use crate::text::title_key;

/// The live maps, by title.
pub(crate) fn list(state: &State) -> Vec<MapSummary> {
    let mut maps: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| live_map(state, page.id).is_some())
        .collect();
    maps.sort_by_cached_key(|page| title_key(page));
    maps.into_iter().map(|page| summary(state, page)).collect()
}

/// One line of the map list, counting the pins shown on it.
fn summary(state: &State, page: &Page) -> MapSummary {
    let pins: Vec<&Pin> = pins_on(state, page.id).collect();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    MapSummary {
        id: page.id,
        title: page.meta.title.clone(),
        picture: image_of(page).map(|image| picture_state(state, image)),
        pins: count(pins.len()),
        conflicts: count(pins.iter().filter(|pin| pin.conflict).count()),
    }
}

/// The pins shown on `map`.
fn pins_on(state: &State, map: PageId) -> impl Iterator<Item = &Pin> {
    let ids = state.pins.forward.get(&map).into_iter().flatten();
    ids.filter_map(|id| state.pins.get(*id))
        .filter(|pin| shown(state, pin))
}

/// One map with its picture and pins.
///
/// # Errors
/// [`ApiError::NotFound`] when `id` is not a live map.
pub(crate) fn get(state: &State, id: PageId) -> Result<MapView, ApiError> {
    let page = live_map(state, id).ok_or(ApiError::NotFound)?;
    let picture = image_of(page).map(|image| {
        let fact = state.pictures.get(&image).copied();
        MapPicture {
            id: image,
            state: fact.map_or(PictureState::NotYet, |fact| fact.state),
            width: fact.map_or(0, |fact| fact.width),
            height: fact.map_or(0, |fact| fact.height),
        }
    });
    let pins = pins_on(state, id).map(|pin| pin_view(state, pin)).collect();
    Ok(MapView {
        id,
        title: page.meta.title.clone(),
        picture,
        pins,
    })
}

/// Sets the picture of the map `id`, when the writer saw `base` and the picture is here.
///
/// # Errors
/// `NotFound`, [`ApiError::Conflict`] when `base` is not the picture now, the picture
/// refusals when the picture is not here, or a storage failure.
pub(crate) fn set_image(
    cx: &mut Ctx<'_>,
    id: PageId,
    base: Option<ImageId>,
    image: ImageId,
) -> Result<(), ApiError> {
    let page = live_map(cx.state, id).ok_or(ApiError::NotFound)?;
    if image_of(page) != base {
        return Err(ApiError::Conflict);
    }
    check_picture(cx.state, image)?;
    let next = with_image(page.clone(), Some(image), cx.now);
    cx.put_page(next)
}

/// Takes the picture off the map `id` when `base` is the picture now; its pins stay.
///
/// # Errors
/// `NotFound`, [`ApiError::Conflict`] when `base` is not the picture now, or a storage failure.
pub(crate) fn remove_image(
    cx: &mut Ctx<'_>,
    id: PageId,
    base: Option<ImageId>,
) -> Result<(), ApiError> {
    let page = live_map(cx.state, id).ok_or(ApiError::NotFound)?;
    if image_of(page) != base {
        return Err(ApiError::Conflict);
    }
    if base.is_none() {
        return Ok(());
    }
    let next = with_image(page.clone(), None, cx.now);
    cx.put_page(next)
}

/// The live map `id`: a page of kind `map` that is not in the trash.
pub(crate) fn live_map(state: &State, id: PageId) -> Option<&Page> {
    state
        .pages
        .get(&id)
        .filter(|page| page.meta.kind.as_str() == builtin::MAP && page.meta.trashed.is_none())
}

/// The picture a map names, if it has one.
pub(crate) fn image_of(page: &Page) -> Option<ImageId> {
    let spec = page.meta.map.as_ref()?;
    spec.image
}

/// A pin as shown: its page's title, and why the page cannot be opened.
fn pin_view(state: &State, pin: &Pin) -> PinView {
    PinView {
        id: pin.id,
        x: pin.x,
        y: pin.y,
        label: pin.label.clone(),
        page: pin.page,
        page_title: state
            .pages
            .get(&pin.page)
            .map_or_else(String::new, |found| found.meta.title.clone()),
        gone: page_gone(state, pin.page),
        conflict: pin.conflict,
        of: pin.of,
    }
}

/// The state of a picture: `NotYet` when the app does not list it.
fn picture_state(state: &State, image: ImageId) -> PictureState {
    state
        .pictures
        .get(&image)
        .map_or(PictureState::NotYet, |fact| fact.state)
}

/// A picture can be shown only while it is here.
fn check_picture(state: &State, image: ImageId) -> Result<(), ApiError> {
    match state.pictures.get(&image).map(|fact| fact.state) {
        Some(PictureState::Here) => Ok(()),
        None | Some(PictureState::NotYet) => Err(ApiError::PictureNotHere),
        Some(PictureState::Removed) => Err(ApiError::PictureRemoved),
        Some(PictureState::Damaged) => Err(ApiError::PictureDamaged),
    }
}

/// The page with its map's picture set to `image`, stamped as changed now.
fn with_image(mut page: Page, image: Option<ImageId>, now: wa_domain::Timestamp) -> Page {
    let extra = page
        .meta
        .map
        .take()
        .map_or_else(Extra::new, |spec| spec.extra);
    page.meta.map = Some(MapSpec { image, extra });
    page.meta.updated = now;
    page
}
