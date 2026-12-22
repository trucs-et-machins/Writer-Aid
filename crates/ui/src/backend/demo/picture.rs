//! Demo answers to the picture calls: the bundled synthetic picture, and no import (the browser
//! reads no files).

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, DropImage, GetImage, ImportImage, Request, decode_args, encode_reply,
};

/// An 8 by 8 synthetic PNG, base64 encoded: a colour gradient, no photograph.
const BUNDLED_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAbElEQVR42hXNQRUAUQhCUaMYhShGeVGIQhSizB+XXA7ODDtouIHBQ4YOM8suWm5h8ZKl+0CskDiBsIioHhx76LiDw0eO3oN/4FVf+J8h0PduzBqZ8x/bxNQPwgaFy192SGgelC0q13/CJaXlA8Z7WAFXOTbyAAAAAElFTkSuQmCC";

/// Answers the picture calls of the demo, or `None` for any other call.
pub fn answer(request: &Request) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetImage::NAME => decode_args::<GetImage>(request)
            .and_then(|_call| encode_reply::<GetImage>(&BUNDLED_PNG.to_owned())),
        DropImage::NAME => encode_reply::<DropImage>(&()),
        ImportImage::NAME => Err(ApiError::Unsupported(
            "the browser demo cannot read or write files".to_owned(),
        )),
        _ => return None,
    };
    Some(reply)
}
