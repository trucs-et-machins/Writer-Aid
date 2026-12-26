//! Demo answers to the picture calls.
//!
//! The browser reads no files, so a pick holds a made-up token. An import takes that token and
//! alternates between the harbour picture and a spare one; `?import=` names the refusal or the
//! older-devices answer an import gives instead.

use std::cell::{Cell, RefCell};

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, DiscardImage, DropImage, GetImage, ImageData, ImagePick, ImportImage,
    ImportedImage, MapGet, MapView, PickImage, PictureState, Request, decode_args, encode_reply,
};
use wa_domain::ImageId;
use wa_workspace::demo_image_id;

use crate::screens::map::import::preview;
use crate::screens::older_devices::preview_devices;

/// The harbour map's picture: a 1200 by 800 PNG drawn for the demo (no real place), base64 encoded.
const BUNDLED_PNG: &str = include_str!("harbour.b64");
/// The spare picture: a 1000 by 700 town plan drawn for the demo, base64 encoded.
const SPARE_PNG: &str = include_str!("spare.b64");

thread_local! {
    /// The token of the pick that an import may still take.
    static PICKED: RefCell<Option<String>> = const { RefCell::new(None) };
    /// How many picks were made, so each token is new.
    static PICKS: Cell<u32> = const { Cell::new(0) };
    /// Whether the next import answers the spare picture (imports alternate).
    static SPARE_NEXT: Cell<bool> = const { Cell::new(true) };
}

/// Answers the picture calls of the demo, or `None` for any other call.
pub fn answer(request: &Request) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        PickImage::NAME => pick(),
        ImportImage::NAME => decode_args::<ImportImage>(request).and_then(|call| import(&call)),
        GetImage::NAME => decode_args::<GetImage>(request).and_then(|call| picture(call.id)),
        DiscardImage::NAME => encode_reply::<DiscardImage>(&()),
        DropImage::NAME => {
            PICKED.with(RefCell::take);
            encode_reply::<DropImage>(&())
        },
        _ => return None,
    };
    Some(reply)
}

/// Holds a new pick under a new token; it replaces an earlier pick.
fn pick() -> Result<Value, ApiError> {
    let number = PICKS.with(|count| {
        let next = count.get() + 1;
        count.set(next);
        next
    });
    let token = format!("demo-pick-{number}");
    PICKED.with(|held| *held.borrow_mut() = Some(token.clone()));
    encode_reply::<PickImage>(&ImagePick::Picked { token })
}

/// Imports the held pick: a refusal or the older-devices question when `?import=` asks for one,
/// else the next picture. A refusal uses the token up; the older-devices question keeps it.
fn import(call: &ImportImage) -> Result<Value, ApiError> {
    let held = PICKED.with(|held| held.borrow().clone());
    let asked = preview::asked_name();
    let previewed = asked.as_deref() == Some("older") && call.anyway;
    if !previewed && held.as_deref() != Some(call.token.as_str()) {
        return Err(ApiError::TokenGone);
    }
    if let Some(refusal) = asked.as_deref().and_then(preview::refusal_named) {
        PICKED.with(RefCell::take);
        return Err(ApiError::Picture(refusal));
    }
    if asked.as_deref() == Some("older") && !call.anyway {
        return Err(ApiError::OldDevices {
            devices: preview_devices(),
        });
    }
    PICKED.with(RefCell::take);
    encode_reply::<ImportImage>(&next_picture())
}

/// The next picture an import gives: the spare one, then the harbour picture, and so on.
fn next_picture() -> ImportedImage {
    let spare = SPARE_NEXT.with(|next| next.replace(!next.get()));
    if spare {
        ImportedImage {
            id: demo_image_id("spare_picture"),
            width: 1000,
            height: 700,
        }
    } else {
        ImportedImage {
            id: demo_image_id("harbour_picture"),
            width: 1200,
            height: 800,
        }
    }
}

/// The bytes of a demo picture.
fn picture(id: ImageId) -> Result<Value, ApiError> {
    let data = if id == demo_image_id("spare_picture") {
        SPARE_PNG
    } else {
        BUNDLED_PNG
    };
    encode_reply::<GetImage>(&ImageData {
        mime: "image/png".to_owned(),
        data: data.to_owned(),
    })
}

/// The state `?picture=notyet|removed|damaged` asks the demo to show for a map's picture.
fn asked() -> Option<PictureState> {
    let search = crate::start::search();
    let (_, value) = crate::start::pairs(&search).find(|(key, _)| *key == "picture")?;
    match value {
        "notyet" => Some(PictureState::NotYet),
        "removed" => Some(PictureState::Removed),
        "damaged" => Some(PictureState::Damaged),
        _ => None,
    }
}

/// Shapes a demo answer for `?picture=`: the map reads as having that picture state, and its
/// picture bytes are refused in the same way. Other answers pass unchanged.
///
/// # Errors
/// The reply's own error, or [`ApiError::Invalid`] when a map answer does not decode.
pub fn shape(request: &Request, reply: Result<Value, ApiError>) -> Result<Value, ApiError> {
    let Some(state) = asked() else {
        return reply;
    };
    match request.name.as_str() {
        MapGet::NAME => {
            let mut view: MapView =
                serde_json::from_value(reply?).map_err(|err| ApiError::Invalid(err.to_string()))?;
            if let Some(picture) = view.picture.as_mut() {
                picture.state = state;
            }
            encode_reply::<MapGet>(&view)
        },
        GetImage::NAME => Err(match state {
            PictureState::Removed => ApiError::PictureRemoved,
            PictureState::Damaged => ApiError::PictureDamaged,
            PictureState::NotYet | PictureState::Here => ApiError::PictureNotHere,
        }),
        _ => reply,
    }
}
