//! Picture calls: the writer picks a file, the shell reads and checks it, and the picked bytes
//! wait in memory under a token until an import takes them (ADR 0027, ADR 0028).

use serde::{Deserialize, Serialize};

use crate::Call;

/// Shows the native picture picker and holds the chosen file in memory under a token.
///
/// Accepts PNG, JPEG and WebP; a new pick replaces the earlier one. Needs an open vault.
/// Answers [`ImagePick::Cancelled`] when the writer cancels.
///
/// The call has no arguments: it is a unit call and encodes as `null`, as `vault.lock` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickImage;

impl Call for PickImage {
    const NAME: &'static str = "image.pick";
    type Reply = ImagePick;
}

/// What [`PickImage`] answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImagePick {
    /// A picture was read and its kind checked; `token` names it for the next import.
    Picked {
        /// Opaque text; holds no path, name or content.
        token: String,
    },
    /// The writer cancelled the picker. Any picture picked earlier is dropped too, so the UI
    /// has no picture after this answer.
    Cancelled,
}

/// Why a picture was refused. A fixed word per reason; never a file name or content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureRefusal {
    /// The file is over 25 MiB.
    TooBig,
    /// The bytes are not a PNG, JPEG or WebP picture.
    NotAPicture,
    /// The bytes are vector or markup, which is never accepted.
    Svg,
    /// The picture has more than one frame.
    Animated,
    /// The JPEG uses four colour components.
    Cmyk,
    /// Decoding needs too much memory: over 160 MiB of pixels, or over about 400 MiB for a progressive JPEG.
    TooLargeDecoded,
    /// A PNG with transparency is over 8 MiB. Produced by the import, not by the pick.
    TransparentTooBig,
    /// The file is damaged, of a rare kind the app doesn't read (12-bit JPEG, over 100 scans), can't be written again, or is not a regular file.
    Unreadable,
}

/// Random id of a stored picture: the same text form as the other ids.
pub type ImageId = wa_domain::Id<()>;

/// Stores the picked picture under `token` as a new picture of the open vault.
///
/// Answers [`ImportedImage`]. The token is used up by a success, a refusal, a storage failure
/// and a drop; a lock drops the picture too. An `OldDevices` refusal leaves the
/// token in place, so the writer can answer with `anyway` without picking again. Errors:
/// [`ApiError::TokenGone`](crate::ApiError) when no picture has that token, the picture
/// refusals, `OldDevices` for the first picture while an older device is listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportImage {
    /// The token [`PickImage`] answered.
    pub token: String,
    /// Goes on past the device check for the first picture of this vault (remembered here).
    #[serde(default)]
    pub anyway: bool,
}

impl Call for ImportImage {
    const NAME: &'static str = "image.import";
    type Reply = ImportedImage;
}

/// What [`ImportImage`] answers: the new picture and its size after cleaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedImage {
    /// The id the picture is kept under.
    pub id: ImageId,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The payload of the app event `picture`: how far the cleaning of an [`ImportImage`] is.
///
/// Sent only for a cleaning that takes more than about half a second, for the newest import
/// and while the vault stays open. The percent never goes down within one import. An event of
/// an earlier import may still arrive late: `token` tells them apart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureProgress {
    /// The token the import was called with; it is used up and opens nothing.
    pub token: String,
    /// 1 to 100; 100 only once the picture is cleaned.
    pub percent: u8,
}

/// Reads the stored bytes of a picture, base64 encoded.
///
/// Answers [`ImageData`]. Errors: [`ApiError::PictureNotHere`](crate::ApiError),
/// `PictureRemoved`, `PictureDamaged` (the bytes do not match the record), `Locked`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetImage {
    /// The picture to read.
    pub id: ImageId,
}

impl Call for GetImage {
    const NAME: &'static str = "image.get";
    type Reply = ImageData;
}

/// What [`GetImage`] answers: enough to build a `data:` URL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageData {
    /// The type of the bytes: `image/png` or `image/jpeg`.
    pub mime: String,
    /// The bytes, base64 encoded.
    pub data: String,
}

/// Removes an imported picture that no map came to use: the writer closed the dialog, or
/// setting it on the map failed. A picture some page names is left alone. Refused while
/// story maps are switched off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscardImage {
    /// The picture to remove.
    pub id: ImageId,
}

impl Call for DiscardImage {
    const NAME: &'static str = "image.discard";
    type Reply = ();
}

/// Drops the picked picture, if there is one. Not part of the contract's list: the import
/// dialog calls it when it closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropImage;

impl Call for DropImage {
    const NAME: &'static str = "image.drop";
    type Reply = ();
}

#[cfg(test)]
mod tests {
    use super::{
        DiscardImage, DropImage, GetImage, ImagePick, ImportImage, PickImage, PictureProgress,
        PictureRefusal,
    };
    use crate::Call as _;

    #[test]
    fn the_import_calls_have_their_wire_names() {
        assert_eq!(ImportImage::NAME, "image.import");
        assert_eq!(GetImage::NAME, "image.get");
        assert_eq!(DropImage::NAME, "image.drop");
        assert_eq!(DiscardImage::NAME, "image.discard");
        let import = crate::Request::new(&ImportImage {
            token: "t".to_owned(),
            anyway: false,
        })
        .expect("packs");
        assert_eq!(
            import.args,
            serde_json::json!({"token": "t", "anyway": false})
        );
        let older: ImportImage =
            serde_json::from_value(serde_json::json!({"token": "t"})).expect("decodes");
        assert!(!older.anyway, "a call without anyway is not anyway");
    }

    #[test]
    fn the_wire_forms_match_the_contract() {
        assert_eq!(PickImage::NAME, "image.pick");
        let picked = ImagePick::Picked {
            token: "t".to_owned(),
        };
        let text = serde_json::to_value(&picked).expect("encodes");
        assert_eq!(text, serde_json::json!({"picked": {"token": "t"}}));
        let cancelled = serde_json::to_value(ImagePick::Cancelled).expect("encodes");
        assert_eq!(cancelled, serde_json::json!("cancelled"));
    }

    #[test]
    fn the_unit_call_is_null_on_the_wire_and_decodes_back() {
        let request = crate::Request::new(&PickImage).expect("packs");
        assert_eq!(request.name, "image.pick");
        assert_eq!(request.args, serde_json::Value::Null);
        let decoded: PickImage = crate::decode_args(&request).expect("decodes");
        assert_eq!(decoded, PickImage);
    }

    #[test]
    fn the_progress_event_holds_a_token_and_a_percent_only() {
        let progress = PictureProgress {
            token: "t".to_owned(),
            percent: 40,
        };
        let text = serde_json::to_value(&progress).expect("encodes");
        assert_eq!(text, serde_json::json!({"token": "t", "percent": 40}));
    }

    #[test]
    fn refusals_are_fixed_words() {
        let too_big = serde_json::to_value(PictureRefusal::TooBig).expect("encodes");
        assert_eq!(too_big, serde_json::json!("tooBig"));
        let not_picture = serde_json::to_value(PictureRefusal::NotAPicture).expect("encodes");
        assert_eq!(not_picture, serde_json::json!("notAPicture"));
    }
}
