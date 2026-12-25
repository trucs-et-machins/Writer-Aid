//! Demo answers to the picture calls: the bundled synthetic picture, and no import (the browser
//! reads no files).

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, DiscardImage, DropImage, GetImage, ImageData, ImportImage, Request,
    decode_args, encode_reply,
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
