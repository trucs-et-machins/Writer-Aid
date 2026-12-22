# ADR 0028: Image crates for untrusted pictures

- **Status:** accepted (2026-12-22), C-F2a. Numbered 0028 because 0027 is the encrypted-images
  decision of scope A. `tauri-plugin-fs` in section 3 lands in a later PR (C-F1).
- **Context:** A picture the writer picks is untrusted input. The app must recognise it from
  its bytes, refuse what it cannot take safely, and decode the rest to 8-bit RGB or RGBA
  before anything is stored. Only PNG, JPEG and WebP are accepted.

## Decision

1. **One image crate, with only three codecs.** `image` 0.25.10 in `crates/app` only, with
   `default-features = false` and features `png`, `jpeg`, `webp`. No GIF, TIFF, BMP, EXR,
   AVIF, SVG or other decoder is built, so none can be reached.
2. **New crates in the lock.** `image` brings `image-webp` 0.2.5, `moxcms` 0.8.1,
   `pxfm` 0.1.30, `byteorder-lite` 0.1.0, `zune-jpeg` 0.5.15 and `zune-core` 0.5.4.
   `image-webp` also needs `quick-error` 2.0.1, a second version beside the 1.2.3 already
   locked. `png` 0.18.1 was already in the lock. Cargo also re-pointed the existing
   `cssparser-macros` 0.7.1 from `syn` 2.0.119 to `syn` 3.0.10, which was already locked
   (its requirement is `>=2, <4`); no lock line was edited by hand.
3. **Versions.** Each is at least 14 days old on 2026-12-22 (Cargo 1.100 refuses younger
   versions). Eligible versions were chosen on purpose: `moxcms` 0.8.2 (2026-12-11) and
   `zune-jpeg` 0.5.17 (2026-12-16) are too young; `zune-core` 0.5.5 (2026-12-15) too.
4. **Licences** (all on `deny.toml`'s allow-list, or satisfied by an `OR` option): `image`
   MIT OR Apache-2.0; `image-webp` MIT OR Apache-2.0; `moxcms` BSD-3-Clause OR Apache-2.0;
   `pxfm` BSD-3-Clause OR Apache-2.0; `byteorder-lite` Unlicense OR MIT (MIT chosen);
   `zune-jpeg` MIT OR Apache-2.0 OR Zlib; `zune-core` MIT OR Apache-2.0 OR Zlib.
5. **Not used:** `kamadak-exif` (BSD-2-Clause, not on the allow-list) and `img-parts`. EXIF
   is dropped by re-encoding, not by parsing.

## Guards the crate does not give us

- **CMYK JPEG.** `image` maps CMYK input to RGB before decoding and calls the result a
  "late failure" in its own code, and the hidden colour space is not public. The gate reads
  the component count of the first frame header itself and refuses four components.
- **Animation.** APNG and animated WebP are detected with `is_apng` and `has_animation`
  before any pixel is decoded.
- **Size.** The decoder's `total_bytes()` (the source's own decoded size) plus the 8-bit copy
  is refused above 160 MiB, before decoding. The copy is 3 bytes a pixel for RGB and 4 for
  RGBA, and is made only when the source is not already 8-bit RGB or RGBA. Example factors:
  8-bit grey 8192 × 4608 is 37.7 MB + 113 MB = 151 MB, accepted; 8-bit grey 12000 × 12000
  (a 183 KB file class) is 144 MB + 432 MB, refused; 16-bit grey 8192 × 4608 is 75.5 MB + 113
  MB = 189 MB, refused; 8-bit RGBA 8192 × 4608 needs no copy, 144 MiB, accepted. Sums are in
  checked arithmetic. The same 160 MiB is the decoder's `max_alloc`.
- **Compressed PNG metadata.** `PngDecoder::new` has no limit, and the `png` crate inflates an
  iCCP profile with the limit as its bound, then drops the profile on error. Built with
  `with_limits`, a 1.14 MB iCCP bomb (1,137,597 bytes, about 180 MB inflated) is capped at
  160 MiB and the picture still decodes; without it the inflation is unbounded (a 0.5 MB file
  reached 534 MB in the checker's probe). zTXt and iTXt are not inflated by decoding at all:
  `png` 0.18.1 `src/text_metadata.rs:257-275` (zTXt) and `:430` (iTXt) keep the compressed
  bytes, inflating only in `decompress_text`, and `src/decoder/stream.rs:1856-1858` charges
  the compressed length against the limit.
- **Other decoders.** The JPEG and WebP constructors allocate no pixel buffer. `image-webp`
  0.2.5 `src/decoder.rs:361` runs `read_data` from `new_with_options`; `:504` reads the ANIM
  chunk with a cap of 6 bytes, and `:622-630` refuses a larger chunk. ICC, EXIF and XMP are
  uncapped but the gate never reads them; alpha is read during decode, after the size check.
  A test checks that a declared 2 GB chunk gives an error; it does not measure allocation.
- **Messages.** Decoder error text is dropped, since it can echo input; refusals are fixed
  strings with no file name. The peak memory of a real 8192 × 4608 decode is not measured yet
  (a later PR adds it).

## Vetting

Status: **open.** `cargo vet --locked` fails on eight packages with no `safe-to-deploy` audit:
`image`, `image-webp`, `moxcms`, `pxfm`, `byteorder-lite`, `quick-error` 2.0.1, `zune-core`,
`zune-jpeg`. A refresh of the imported audits did not cover them. The weekly procedure in
[dependency updates](../guides/dependency-updates.md) allows exemptions only for patch or
minor bumps of crates already in `main`'s lock, so none is added here, and no review is
claimed. Either an audit lands upstream or the owner decides the exemption.

## Consequences

- The gate is the only route from picked bytes to decoded pixels; `wa-app` is the only
  crate that depends on `image`.
- Later PRs add `tauri-plugin-fs` as a direct dependency (C-F1, same ADR family): the
  version already in the lock, with its plugin registered for Android only.
- Updates to `image` go through the normal 14-day rule; a decoder security fix follows the
  high or critical exception in ADR 0007.
