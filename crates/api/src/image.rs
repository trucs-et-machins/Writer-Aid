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

#[cfg(test)]
mod tests {
    use super::{ImagePick, PickImage, PictureRefusal};
    use crate::Call as _;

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
    fn refusals_are_fixed_words() {
        let too_big = serde_json::to_value(PictureRefusal::TooBig).expect("encodes");
        assert_eq!(too_big, serde_json::json!("tooBig"));
        let not_picture = serde_json::to_value(PictureRefusal::NotAPicture).expect("encodes");
        assert_eq!(not_picture, serde_json::json!("notAPicture"));
    }
}
