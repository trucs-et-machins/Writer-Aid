/// Why a picture was not accepted. Carries no file name and no picture content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The file is larger than [`MAX_INPUT_BYTES`](super::MAX_INPUT_BYTES).
    TooBig,
    /// The bytes are not a PNG, JPEG or WebP picture.
    NotAPicture,
    /// The bytes are markup (SVG or XML), which is never decoded.
    Svg,
    /// The picture has more than one frame (APNG or animated WebP).
    Animated,
    /// The JPEG uses four colour components (CMYK or YCCK).
    Cmyk,
    /// The header declares more decoded bytes than [`MAX_DECODED_BYTES`](super::MAX_DECODED_BYTES).
    TooLargeDecoded,
    /// The file is truncated, corrupted or uses a feature this build cannot decode.
    Unreadable,
}

impl Refusal {
    /// A fixed English reason, safe to show or log.
    pub(crate) const fn reason(self) -> &'static str {
        match self {
            Self::TooBig => "the picture file is over 25 MiB",
            Self::NotAPicture => "the file is not a PNG, JPEG or WebP picture",
            Self::Svg => "vector and markup files are not accepted as pictures",
            Self::Animated => "animated pictures are not accepted",
            Self::Cmyk => "CMYK pictures are not accepted",
            Self::TooLargeDecoded => "the picture is over 160 MiB decoded",
            Self::Unreadable => "the picture is damaged or cannot be read",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason())
    }
}
