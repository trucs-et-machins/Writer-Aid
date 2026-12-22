# Pictures: cleaning before they are kept

How `images::ingest` (`crates/app/src/images/clean.rs`) turns a picked picture into the bytes that
are kept. The decision and its reasons are in [ADR 0028](../adr/0028-image-crates.md); this file
has the mechanics and the measurements.

`ingest` decodes, shrinks, applies the orientation, keeps only an RGB colour profile and writes the
output. The input bytes are dropped after the metadata is read and before shrinking.

## Steps

- **Orientation.** EXIF tag 0x0112 from a JPEG APP1, PNG `eXIf` or WebP `EXIF`; first IFD only,
  every entry bounds-checked. Damage reads as 1, never a refusal. Shrinking before rotation gives
  the same result.
- **Shrink.** Longest side over 4096 becomes 4096 (Lanczos3 on premultiplied samples, so transparent
  pixels never darken neighbours); the short side is rounded, never 0.
- **Profile.** Kept only if RGB and at most 1 MiB, copied unchanged (it may carry its own
  description, maker and date). A PNG profile is inflated under twice the limit, then checked
  against 1 MiB. Larger, grey, CMYK or unreadable profiles are dropped; the picture is still
  accepted.
- **Output.** JPEG in gives JPEG at quality 90, 4:4:4; over 8 MiB it steps to 80, 70, then 60. Still
  over 8 MiB at 60: the longest side goes to three quarters and the JPEG is encoded again at 60,
  repeated until it fits; never refused for size. PNG or WebP in gives PNG; an opaque PNG over 8 MiB
  gives JPEG by the same rule; a transparent one over 8 MiB is refused (`TransparentTooLarge`). The
  PNG encoder writes into a sink capped at 8 MiB and stops as soon as it passes. Alpha 255
  everywhere is dropped.
- **Metadata.** Nothing else is written. Tests read output bytes for injected GPS-like text, names,
  comments, XMP and text chunks, and find none.

## Memory and time

Release build, one process, 8192 by 4608 RGBA gradient PNG (160 KB) to 4096 by 2304 PNG (155 KB):
peak resident 227 MB. On a loaded machine: decode 0.31 s, shrink 3.6 to 4.5 s, PNG encode
(`Balanced`) 0.32 s; total 4.3 to 5.2 s. Shrinking dominates.

## Tried, not kept

- Row-wise shrink (same pixels, each source row premultiplied once): 3.96 s against 3.58 s for the
  committed code under the same load. No halving, so it was reverted.
- Compression on the same shrunk pictures. Photograph-like (noise over a gradient): `Fastest` 0.25
  s, 13.1 MB; `Fast` 0.9 s, 12.5 MB; `Balanced` 3.1 to 5.8 s, 7.0 MB; `High` 9.3 to 18.4 s, 6.6 MB.
  Map-like (flat colours, grid lines): `Fastest` 0.07 s, 6.5 MB; `Fast` 0.23 s, 1.29 MB; `Balanced`
  0.21 to 0.38 s, 153 KB. `Fast` makes the files 78% and 8.4 times larger, over the 15% limit, so
  `Balanced` stays.

## Dependencies

The base branch's `Cargo.lock` was the start; `cargo metadata --offline` then added `byteorder-lite`
0.1.0, `image-webp` 0.2.5, `jpeg-decoder` 0.3.2, `jpeg-encoder` 0.7.1 and `quick-error` 2.0.1. Cargo
also moved `cssparser-macros` 0.7.1 from `syn` 2.0.119 to `syn` 3.0.10 by its own resolution; kept,
and no lock line was edited by hand.

## Tests

`crates/app/src/images/tests/`: synthetic pictures built in memory (PNG with `png`; JPEG and WebP
with the encoders in ADR 0028) and committed fixture bytes for what an encoder cannot make. Fixtures
come from libjpeg's `cjpeg` and `jpegtran`, libwebp's `cwebp` and ImageMagick; doc comments say how.
Expected pixels come from the source formula, never from the decoder under test. Lossy WebP is
checked within 8 levels on a smooth pattern (8 x, 8 y, 4 (x + y)); non-interleaved JPEG fixtures
(baseline, one component per scan, with and without restart markers) use the same pattern. The
decompression bombs (iCCP, zTXt/iTXt) and declared-size refusals are kept.

`crates/app/src/images/tests/clean_*.rs` cover each step. The timing harness `clean_peak.rs` is
ignored and is run by hand in a release build with the environment variables named in its doc
comments.