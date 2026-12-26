//! What the map screen holds: the map as read, and its picture's bytes.
//!
//! The bytes live in memory only, and the screen drops them when it goes. A reply to an older
//! request is dropped; the picture is read again only when its id or state changed.

use leptos::prelude::{
    Callable, Callback, GetValue, RwSignal, Set, SetValue, StoredValue, UpdateValue, With,
    WithUntracked,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, GetImage, GetPage, ImageData, MapGet, MapPicture, MapView, PictureState};
use wa_domain::{ImageId, PageId, PinId, builtin};

use super::edit::Editing;
use super::rename::Rename;
use crate::state::AppState;

/// The map as read: not yet, not here, or with its picture and pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    /// The first answer has not come.
    Waiting,
    /// No live map has this id (unknown, or in the trash).
    Missing,
    /// The map, with its pins.
    Found(MapView),
}

/// A picture ready to show: its `data:` URL and its size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    /// The `data:` URL of the bytes.
    pub url: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// What the picture area shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picture {
    /// The map has no picture.
    Absent,
    /// Its bytes are being read.
    Reading,
    /// The picture, ready to show.
    Shown(Bitmap),
    /// The picture is not shown; why.
    Missing(PictureState),
    /// The bytes could not be read this time.
    Failed,
}

/// The map screen's signals. Cheap to copy; created once per map.
#[derive(Clone, Copy, Debug)]
pub struct MapState {
    /// The map's page.
    pub id: PageId,
    /// The map as read.
    pub loaded: RwSignal<Loaded>,
    /// The picture area.
    pub picture: RwSignal<Picture>,
    /// The pin whose card is open.
    pub peek: RwSignal<Option<PinId>>,
    /// Whether the pin list is open beside the picture.
    pub list: RwSignal<bool>,
    /// The page's preview for the open card: the page and what it said.
    pub preview: RwSignal<Option<(PageId, crate::screens::graph::preview::Preview)>>,
    /// Counts requests for the map, so an older reply is dropped.
    pub asked: StoredValue<u32>,
    /// The picture last asked for: its id and state.
    pub key: StoredValue<Option<(ImageId, PictureState)>>,
    /// The pin editing state: placing, moving, the pin form.
    pub edit: Editing,
    /// The rename dialog's signals, behind one handle to keep this value small.
    pub renaming: StoredValue<Rename>,
}

impl MapState {
    /// Empty state for the map `id`.
    pub fn new(id: PageId) -> Self {
        Self {
            id,
            loaded: RwSignal::new(Loaded::Waiting),
            picture: RwSignal::new(Picture::Absent),
            peek: RwSignal::new(None),
            list: RwSignal::new(false),
            preview: RwSignal::new(None),
            asked: StoredValue::new(0),
            key: StoredValue::new(None),
            edit: Editing::new(),
            renaming: StoredValue::new(Rename::new()),
        }
    }

    /// The rename dialog: open, and the title as typed.
    pub fn rename(self) -> Rename {
        self.renaming.get_value()
    }

    /// Reads the map again. `go` leads to another address (a page that is not a map).
    pub fn reload(self, app: AppState, go: Callback<String>) {
        self.asked.update_value(|n| *n = n.wrapping_add(1));
        let mine = self.asked.get_value();
        spawn_local(async move {
            let reply = app.call(&MapGet { id: self.id }).await;
            if self.asked.try_get_value() != Some(mine) {
                return;
            }
            match reply {
                Ok(view) => self.found(app, view),
                Err(ApiError::NotFound) => self.missing(app, go, mine),
                Err(error) => app.toasts.error(&error),
            }
        });
    }

    /// Takes a map that was read: its picture is read only if it changed.
    fn found(self, app: AppState, view: MapView) {
        let picture = view.picture;
        self.loaded.set(Loaded::Found(view));
        let now = picture.map(|p| (p.id, p.state));
        if self.key.get_value() == now {
            return;
        }
        self.key.set_value(now);
        match picture {
            None => self.picture.set(Picture::Absent),
            Some(MapPicture {
                state: PictureState::Here,
                id,
                width,
                height,
            }) => {
                self.picture.set(Picture::Reading);
                self.read(app, id, (width, height));
            },
            Some(other) => {
                self.picture.set(Picture::Missing(other.state));
            },
        }
    }

    /// Fetches the bytes of a picture that is here; a reply for a picture since replaced is dropped.
    fn read(self, app: AppState, id: ImageId, (width, height): (u32, u32)) {
        spawn_local(async move {
            let reply = app.call(&GetImage { id }).await;
            if self.key.try_get_value() != Some(Some((id, PictureState::Here))) {
                return;
            }
            let next = match reply {
                Ok(data) => shown(&data, width, height),
                Err(ApiError::PictureNotHere) => Picture::Missing(PictureState::NotYet),
                Err(ApiError::PictureRemoved) => Picture::Missing(PictureState::Removed),
                Err(ApiError::PictureDamaged) => Picture::Missing(PictureState::Damaged),
                Err(error) => {
                    app.toasts.error(&error);
                    Picture::Failed
                },
            };
            self.picture.set(next);
        });
    }

    /// No live map has the id: a page of another kind opens as an ordinary page, anything else is not here.
    fn missing(self, app: AppState, go: Callback<String>, mine: u32) {
        spawn_local(async move {
            let page = app.call(&GetPage { id: self.id }).await;
            if self.asked.try_get_value() != Some(mine) {
                return;
            }
            match page {
                Ok(view) if view.page.meta.kind.as_str() != builtin::MAP => {
                    go.run(format!("/page/{}", self.id));
                },
                _ => self.loaded.set(Loaded::Missing),
            }
        });
    }

    /// This map with the picture last read, as its kept view is filed.
    pub fn shown(self) -> super::memory::Shown {
        (self.id, self.key.get_value().map(|(image, _)| image))
    }

    /// Whether the picture area shows a picture (tracked).
    pub fn has_picture(self) -> bool {
        self.picture.with(|p| matches!(p, Picture::Shown(_)))
    }

    /// The pins of the map as read (tracked), empty while not found.
    pub fn pins(self) -> Vec<wa_api::PinView> {
        self.loaded.with(|l| match l {
            Loaded::Found(view) => view.pins.clone(),
            Loaded::Waiting | Loaded::Missing => Vec::new(),
        })
    }

    /// Whether the map was read (untracked).
    pub fn is_found(self) -> bool {
        self.loaded
            .with_untracked(|l| matches!(l, Loaded::Found(_)))
    }
}

/// A picture shown from its stored bytes.
fn shown(data: &ImageData, width: u32, height: u32) -> Picture {
    Picture::Shown(Bitmap {
        url: format!("data:{};base64,{}", data.mime, data.data),
        width,
        height,
    })
}
