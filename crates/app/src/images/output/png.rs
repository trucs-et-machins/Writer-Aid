//! PNG writer: 8-bit, the picture's own channels, and its colour profile when one is given.
//! The output stops being written as soon as it passes the limit.

use std::borrow::Cow;
use std::io::{self, Write};

use png::{BitDepth, ColorType, Info};
use zeroize::{Zeroize, Zeroizing};

use super::super::{Channels, Picture, Refusal};

/// The result of a PNG encode that may stop at a size limit.
#[derive(Debug)]
pub(super) enum Encoded {
    /// The whole PNG, within the limit.
    Fits(Zeroizing<Vec<u8>>),
    /// The PNG passed the limit; writing stopped there and the bytes written were wiped.
    Over,
}

/// A sink that holds at most `limit` bytes and records when a write would pass it.
struct Capped {
    out: Zeroizing<Vec<u8>>,
    limit: usize,
    over: bool,
}

impl Write for Capped {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.out.len().saturating_add(buf.len()) > self.limit {
            self.over = true;
            return Err(io::Error::other("the PNG is over the limit"));
        }
        self.out.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The picture as a PNG with no text or metadata chunks, or [`Encoded::Over`] once it would pass
/// `limit` bytes. Nothing past the limit is ever held.
///
/// # Errors
///
/// Returns [`Refusal::CannotWrite`] if the encoder fails for another reason.
pub(super) fn encode_within(
    picture: &Picture,
    profile: Option<&[u8]>,
    limit: usize,
) -> Result<Encoded, Refusal> {
    let mut info = Info::with_size(picture.width(), picture.height());
    info.color_type = match picture.channels() {
        Channels::Rgb => ColorType::Rgb,
        Channels::Rgba => ColorType::Rgba,
    };
    info.bit_depth = BitDepth::Eight;
    info.icc_profile = profile.map(Cow::Borrowed);
    let mut sink = Capped {
        out: Zeroizing::new(Vec::new()),
        limit,
        over: false,
    };
    match write_into(&mut sink, info, picture.pixels()) {
        Ok(()) => Ok(Encoded::Fits(sink.out)),
        Err(_) if sink.over => {
            sink.out.zeroize();
            Ok(Encoded::Over)
        },
        Err(_) => Err(Refusal::CannotWrite),
    }
}

fn write_into(out: &mut Capped, info: Info<'_>, data: &[u8]) -> Result<(), png::EncodingError> {
    let encoder = png::Encoder::with_info(out, info)?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()
}

#[cfg(test)]
mod tests {
    use super::{Capped, Encoded, encode_within};
    use crate::images::{Channels, Picture};
    use std::io::Write;
    use zeroize::Zeroizing;

    #[test]
    fn the_sink_never_holds_more_than_its_limit() {
        let mut sink = Capped {
            out: Zeroizing::new(Vec::new()),
            limit: 100,
            over: false,
        };
        sink.write_all(&[1; 60]).expect("the first 60 bytes fit");
        assert!(sink.write_all(&[2; 60]).is_err());
        assert!(sink.over);
        assert_eq!(sink.out.len(), 60);
    }

    #[test]
    fn a_sink_takes_exactly_its_limit_and_refuses_one_byte_more() {
        let mut sink = Capped {
            out: Zeroizing::new(Vec::new()),
            limit: 10,
            over: false,
        };
        sink.write_all(&[1; 9]).expect("nine of ten bytes fit");
        sink.write_all(&[1]).expect("the tenth byte fits exactly");
        assert!(sink.write_all(&[2]).is_err(), "an eleventh byte is refused");
        assert!(sink.over);
        assert_eq!(sink.out.len(), 10);
    }

    #[test]
    fn a_png_of_exactly_the_limit_fits_and_one_byte_less_refuses_it() {
        let data: Vec<u8> = (0..32 * 32 * 3_u32)
            .map(|i| u8::try_from(i.wrapping_mul(40_503).rotate_right(9) % 256).unwrap_or(0))
            .collect();
        let picture = Picture::new(32, 32, Channels::Rgb, data);
        let size = match encode_within(&picture, None, 1 << 20) {
            Ok(Encoded::Fits(bytes)) => bytes.len(),
            other => panic!("expected a fitting PNG, got {other:?}"),
        };
        match encode_within(&picture, None, size) {
            Ok(Encoded::Fits(bytes)) => assert_eq!(bytes.len(), size),
            other => panic!("a PNG of exactly the limit must fit, got {other:?}"),
        }
        assert!(matches!(
            encode_within(&picture, None, size - 1),
            Ok(Encoded::Over)
        ));
    }

    #[test]
    fn an_encode_stops_at_a_small_limit_and_fits_at_a_large_one() {
        let data: Vec<u8> = (0..64 * 64 * 3_u32)
            .map(|i| u8::try_from(i.wrapping_mul(2_654_435_761) >> 24).unwrap_or(0))
            .collect();
        let picture = Picture::new(64, 64, Channels::Rgb, data);
        assert!(matches!(
            encode_within(&picture, None, 100),
            Ok(Encoded::Over)
        ));
        match encode_within(&picture, None, 1 << 20) {
            Ok(Encoded::Fits(bytes)) => assert!(bytes.len() > 100),
            other => panic!("expected a fitting PNG, got {other:?}"),
        }
    }
}
