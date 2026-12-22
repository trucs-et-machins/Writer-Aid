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
    /// The JPEG is 12-bit, arithmetic, lossless or has an unusual component count.
    UnsupportedJpeg,
    /// The JPEG has more than [`MAX_SCANS`](super::limits::MAX_SCANS) scans.
    TooManyScans,
    /// The header declares more decoded bytes than [`MAX_DECODED_BYTES`](super::MAX_DECODED_BYTES).
    TooLargeDecoded,
    /// A progressive JPEG needs more than [`MAX_PROGRESSIVE_BYTES`](super::limits::MAX_PROGRESSIVE_BYTES).
    TooLargeProgressive,
    /// The file is truncated, corrupted or uses a feature this build cannot decode.
    Unreadable,
    /// A picture with transparency is over 8 MiB as PNG, and no JPEG can keep the alpha.
    TransparentTooLarge,
    /// The cleaned picture could not be written in its output format.
    CannotWrite,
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
            Self::UnsupportedJpeg => "this kind of JPEG is not accepted",
            Self::TooManyScans => "the JPEG has more than 100 scans",
            Self::TooLargeDecoded => "the picture is over 160 MiB decoded",
            Self::TooLargeProgressive => "the progressive JPEG needs over 400 MiB to decode",
            Self::Unreadable => "the picture is damaged or cannot be read",
            Self::TransparentTooLarge => "a picture with transparency is over 8 MiB as PNG",
            Self::CannotWrite => "the picture could not be written",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason())
    }
}
