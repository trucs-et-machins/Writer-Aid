use zeroize::Zeroize;

/// Colour channels of a [`Picture`]: 8-bit RGB, or RGB with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Channels {
    /// Red, green and blue.
    Rgb,
    /// Red, green, blue and alpha.
    Rgba,
}

impl Channels {
    /// Channels for a picture with or without an alpha channel.
    pub(crate) const fn from_alpha(alpha: bool) -> Self {
        if alpha { Self::Rgba } else { Self::Rgb }
    }

    /// Bytes per pixel.
    pub(crate) const fn count(self) -> u64 {
        match self {
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    /// Samples per pixel, as a platform size.
    pub(crate) const fn samples(self) -> usize {
        match self {
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// A decoded picture: 8-bit samples, row by row, with no metadata. Samples are wiped on drop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Picture {
    width: u32,
    height: u32,
    channels: Channels,
    pixels: Vec<u8>,
}

impl Picture {
    /// Wraps decoded samples. `pixels` must hold `width × height` pixels of `channels`.
    pub(crate) const fn new(width: u32, height: u32, channels: Channels, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            channels,
            pixels,
        }
    }

    /// Width in pixels.
    pub(crate) const fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub(crate) const fn height(&self) -> u32 {
        self.height
    }

    /// The colour channels of each pixel.
    pub(crate) const fn channels(&self) -> Channels {
        self.channels
    }

    /// The samples, row by row, top to bottom.
    pub(crate) fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Width and height as platform sizes.
    pub(crate) fn dims(&self) -> (usize, usize) {
        (
            usize::try_from(self.width).unwrap_or(0),
            usize::try_from(self.height).unwrap_or(0),
        )
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.pixels.zeroize();
    }
}

/// Bytes of `width × height` pixels with `samples` bytes each, or `None` when that overflows.
pub(crate) fn area_bytes(width: u32, height: u32, samples: u64) -> Option<u64> {
    u64::from(width)
        .checked_mul(u64::from(height))?
        .checked_mul(samples)
}
