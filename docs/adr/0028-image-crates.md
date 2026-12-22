# ADR 0028: Codecs for untrusted pictures

- **Status:** accepted (2026-12-22). Numbered 0028 because 0027 is the encrypted-images
  decision. Replaces the earlier draft that used the `image` crate; that draft never reached
  `main`.
- **Context:** A picture the writer picks is untrusted input. The app must recognise it from
  its bytes, refuse what it cannot take safely, and decode the rest to 8-bit RGB or RGBA
  before anything is stored. Only PNG, JPEG and WebP are accepted.

## Decision

1. **Three codecs, no umbrella crate.** `png` 0.18.1, `image-webp` 0.2.5 and `jpeg-decoder`
   0.3.2 are normal dependencies of `wa-app`. `jpeg-decoder` has default features off and
   `platform_independent` on, so its SIMD code is compiled out and the crate is built with
   `forbid(unsafe_code)`. `jpeg-encoder` 0.7.1 (default features, never `simd`) is a
   dev-dependency here, used only to make test pictures; the next PR makes it a normal one.
2. **Our own gate in front of the codecs.** Everything is decided from the bytes before any
   pixel is decoded (`crates/app/src/images/`). The JPEG marker walk is ours: about 230 lines
   in `jpeg/walk.rs`, reading the frame header and counting scans.
3. **Output.** Always 8-bit RGB or RGBA (`Picture`). JPEG grey (L8) is repeated into RGB;
   PNG 16-bit samples are rounded to 8 bits as `round(v / 257)`. No metadata is kept.
   Orientation, colour profiles, shrinking, encoding and the import command are not in this
   decision; they come in later PRs.

## Why not `image`

`image` 0.25.10 with its `png`, `jpeg` and `webp` features brings more than the gate needs.
Measured on the lock (lines of `.rs`, `unsafe` lines):

| Package | Lines | Unsafe | Note |
|---|---|---|---|
| `moxcms` 0.8.1 | 42,813 | 344 | colour transforms; the gate never builds one |
| `pxfm` 0.1.30 | 102,970 | 224 | maths, used only by `moxcms` |
| `zune-jpeg` 0.5.15 | 9,737 | 79 | wrong pixels, see below |
| `zune-core` 0.5.4 | 3,282 | 0 | used by `zune-jpeg` |
| `image` 0.25.10 | 37,680 | 6 | the wrapper |

Together 196,482 lines and 653 unsafe lines. The set chosen here adds 22,945 lines and 17
unsafe lines (`image-webp` 0, `jpeg-decoder` 16, `byteorder-lite` 1, `quick-error` 0).

`zune-jpeg` 0.5.15 decoded 200 of 2,581 test pictures wrong (mean error above 6 levels) against libjpeg (the reference); `jpeg-decoder` 0.3.2 decoded all 2,581 within the same bound. The failures were on files with non-interleaved scans (and their restart-marker variants). The app re-encodes what it decodes, so a wrong decode would be stored for good. Pillow (libjpeg-turbo) was the reference for both. `zune-jpeg` 0.5.17 was
too young (2026-12-16) to be eligible on 2026-12-22.

In a prototype, PNG and WebP output matched `image` within one level on the same files (16-bit rounding was the only difference), so the switch costs no visible quality.

## Licences

All on `deny.toml`'s allow-list except one: `jpeg-encoder` is `(MIT OR Apache-2.0) AND IJG`.
A `[[licenses.exceptions]]` entry allows IJG for that crate only; it is not added to the
global list. The IJG licence is free for any use, and its duties apply now, since the shipped
`jpeg-decoder` carries IJG-derived code: the binary must say the software is "based in part on
the work of the Independent JPEG Group", keep the no-warranty text, and not use IJG's name for
publicity. The notices file entries and that credit sentence ship with this change; they were added by pull request 92, now in the base branch.

Borrowed code that is not stated in the packages' licence files (checked by reading, see
`LICENCES.md`): `jpeg-decoder` derives its colour formula from libjpeg-turbo (IJG); `image-webp` has code based on libwebp (BSD-3-Clause) and follows RFC 6386 (BSD-3-Clause). Their notice texts ship with this change, in the same generated notices file.

Licence names: `byteorder-lite` is `Unlicense OR MIT` (MIT chosen); `image-webp`,
`jpeg-decoder` and `quick-error` are MIT or Apache-2.0; `png` was already shipped.

## Vetting

`cargo vet --locked` passes with five new exemptions, approved by the owner on 2026-12-22:
`image-webp` 0.2.5, `byteorder-lite` 0.1.0, `quick-error` 2.0.1, `jpeg-decoder` 0.3.2
(`safe-to-deploy`) and `jpeg-encoder` 0.7.1 (`safe-to-run`, dev-only). `png` already had one.
The exemption count in `quality/budget.toml` is 512.

Checked for this decision: no `build.rs`, no network, process or environment access in these crates; no RUSTSEC advisory against them. `jpeg-decoder`'s SSSE3 code was
read and is compiled out; `image-webp` has no `unsafe`.

## Guards

- **Input.** Over 25 MiB: refused. Markup (after an optional BOM): refused. Format from the
  magic bytes only; anything else: refused as not a picture.
- **Decoded size.** Source buffer plus 8-bit copy, checked arithmetic, before allocation:
  over 160 MiB refused. Copies are made for 16-bit samples and for grey pictures expanded to
  RGB; RGB and RGBA at 8 bits need none.
- **JPEG.** Refused from the markers before decoding: 12-bit, arithmetic, lossless,
  hierarchical, component counts other than 1 or 3 (four components are reported as CMYK); more than 100
  scans; a size over 160 MiB; progressive output plus coefficients over 400 MiB (coefficients
  counted at 2 bytes each, over whole MCUs). The 400 MiB budget counts only that output and
  those coefficients. The measured process peak of a 6000 by 7600 4:4:4 progressive file
  (1.1 MB) was 542 MB, in 0.6 s, because the decoder keeps other buffers; the budget does not
  cover them. A file with no end-of-image marker is truncated and refused. Progressive files
  are accepted. Only 8-bit RGB and grey output are accepted,
  and no colour transform is set by hand.
- **PNG.** The `png` crate's allocation limit is set to the same 160 MiB. Text and iCCP chunks
  are skipped unread (`set_ignore_text_chunk`, `set_ignore_iccp_chunk`); a later change that
  needs the profile will read it with its own limit. Expansion of
  palettes, low bit depths and transparency is done by the decoder (`EXPAND`); 16-bit samples
  are rounded by us. An animation chunk (`acTL`, APNG) is refused.
- **WebP.** The decoder's memory limit is set to 160 MiB, which covers metadata chunks.
  Lossy, lossless and alpha are accepted; animation is refused.
- **Messages.** Decoder error texts are dropped; refusals are fixed strings with no file
  name, no content and no path.

## Known risk

`image-webp` issue 197: lossless Huffman groups are not covered by any limit in that crate.
Measured on the release build on this computer, repeated runs differ: a 5.0 MB crafted file peaked at about 690 MB, taking 0.5 to 0.8 s; a 25.5 MB crafted file peaked at about 870 MB, taking 0.9 to 1.4 s. The gate's size check reads the header only and cannot see
the groups. The owner has accepted this for now. Remove this entry when the upstream issue is
fixed.

## Lock file

The base branch's `Cargo.lock` was the starting point; `cargo metadata --offline` then added
`byteorder-lite` 0.1.0, `image-webp` 0.2.5, `jpeg-decoder` 0.3.2, `jpeg-encoder` 0.7.1 and
`quick-error` 2.0.1. Cargo also moved `cssparser-macros` 0.7.1 from `syn` 2.0.119 to `syn`
3.0.10 by its own resolution; that result is kept, and no lock line was edited by hand.

## Tests

`crates/app/src/images/tests/`: synthetic pictures built in memory (PNG with the `png`
crate, JPEG and WebP with the encoders above), and committed fixture bytes for the cases
an encoder cannot make. Fixtures are made with libjpeg's `cjpeg` and `jpegtran`, libwebp's
`cwebp` and ImageMagick, and their doc comments say how. Expected pixels come from the source
formula, never from the decoder under test. Lossy WebP is checked within 8 levels on a smooth
pattern (8 x, 8 y, 4 (x + y)). The non-interleaved JPEG fixtures (baseline, one component per
scan, with and without restart markers) come from the same pattern. The decompression bombs
(iCCP and zTXt/iTXt) and the declared-size refusals are kept.

## Consequences

- `wa-app` is the only crate that depends on these codecs. The gate is the only route from
  picked bytes to decoded pixels.
- Look again at `zune-jpeg` in 2027. It may then pass the same corpus and its non-interleaved
  bug may be closed; switching costs one module, but the marker walk stays.
- A decoder security fix follows the high or critical exception in ADR 0007.

## Cleaning before keeping

`images::ingest` (`crates/app/src/images/clean.rs`) decodes, shrinks, applies the orientation,
keeps only an RGB colour profile and writes the output. The input bytes are dropped after the
metadata is read and before shrinking.

- **Orientation.** EXIF tag 0x0112 from a JPEG APP1, a PNG `eXIf` or a WebP `EXIF` chunk; the
  first IFD only, every entry bounds-checked. Any damage reads as 1, never a refusal.
- **Shrink.** Longest side over 4096 becomes 4096 (Lanczos3, premultiplied samples); the short
  side is rounded and is never 0. Shrinking runs before rotation: the result is the same.
- **Profile.** Kept only if it is RGB and at most 1 MiB; a PNG profile is inflated under that
  limit. Larger, grey, CMYK or unreadable profiles are dropped and the picture is still accepted.
- **Output.** JPEG in gives JPEG at quality 90, 4:4:4; over 8 MiB it steps to 80, 70, then 60
  and is never refused. PNG or WebP in gives PNG; an opaque PNG over 8 MiB gives JPEG; a
  transparent one over 8 MiB is refused (`TransparentTooLarge`). Alpha 255 everywhere is dropped.
- **Metadata.** Nothing else is written. Tests read the output bytes for injected GPS-like text,
  names, comments, XMP and text chunks, and find none.
- **Memory and time** (release build, one process, 8192 by 4608 RGBA gradient PNG of 160 KB,
  output 4096 by 2304 PNG of 155 KB): peak resident 227 MB, 5.2 s.
- **Dependency.** `jpeg-encoder` 0.7.1 (default features, no `simd`) is a normal dependency now;
  its vet exemption is `safe-to-deploy`. Its IJG licence notice is in the generated notices.
