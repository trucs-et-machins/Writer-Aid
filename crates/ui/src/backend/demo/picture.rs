//! Demo answers to the picture calls: the bundled synthetic picture, and no import (the browser
//! reads no files).

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, DiscardImage, DropImage, GetImage, ImageData, ImportImage, MapGet,
    MapView, PictureState, Request, decode_args, encode_reply,
};

/// The demo map's picture: a 1200 by 800 PNG drawn for the demo (no real place), base64 encoded.
const BUNDLED_PNG: &str = include_str!("harbour.b64");

/// Answers the picture calls of the demo, or `None` for any other call.
pub fn answer(request: &Request) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetImage::NAME => decode_args::<GetImage>(request).and_then(|_call| {
            encode_reply::<GetImage>(&ImageData {
                mime: "image/png".to_owned(),
                data: BUNDLED_PNG.to_owned(),
            })
        }),
        DiscardImage::NAME => encode_reply::<DiscardImage>(&()),
        DropImage::NAME => encode_reply::<DropImage>(&()),
        ImportImage::NAME => Err(ApiError::Unsupported(
            "the browser demo cannot read or write files".to_owned(),
        )),
        _ => return None,
    };
    Some(reply)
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
