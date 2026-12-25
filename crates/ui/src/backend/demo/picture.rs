//! Demo answers to the picture calls: the bundled synthetic picture, and no import (the browser
//! reads no files).

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, DiscardImage, DropImage, GetImage, ImageData, ImportImage, Request,
    decode_args, encode_reply,
};

/// A 12 by 8 synthetic PNG, base64 encoded: a colour gradient, no photograph. Its 3:2 shape is
/// that of the demo map's picture size.
const BUNDLED_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAwAAAAICAIAAABChommAAAAuklEQVR42g3KMZFFIQxA0ZXzJSCBMiU1FQIoUJBBwZ1IYKKAIgKoqJGz79Tn7yckIQtFaMIQpmDCErZwhCf8/Sqpkiul0iqjMitWWZVdOZVXv9RJndwpndYZndmxzurszum8/iUlKVkpSlOGMhVTlrKVozz9kpGMbBSjGcOYhhnL2MYxnn3JSU52itOc4UzHnOVs5zjPvxSkIAclaMEIZmDBCnZwghdfuqRLvpRLu4zLvNhlXfblXN7lH02zneG5zapHAAAAAElFTkSuQmCC";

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
