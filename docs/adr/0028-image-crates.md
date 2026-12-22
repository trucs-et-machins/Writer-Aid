# ADR 0028: Codecs for untrusted pictures

- **Status:** accepted (2026-12-22). Numbered 0028 because 0027 is the encrypted-images decision.
  Replaces the earlier `image`-crate draft, which never reached `main`.
- **Context:** A picked picture is untrusted input. The app recognises it from its bytes, refuses
  what it cannot take safely, and decodes the rest to 8-bit RGB or RGBA before anything is stored.
  Only PNG, JPEG and WebP are accepted.

## Decision

1. **Three codecs, no umbrella crate.** `png` 0.18.1, `image-webp` 0.2.5 and `jpeg-decoder` 0.3.2
   are normal dependencies of `wa-app`. `jpeg-decoder` has default features off and
   `platform_independent` on, so its SIMD code is compiled out and the crate is built with
   `forbid(unsafe_code)`. `jpeg-encoder` 0.7.1 (default features, never `simd`) is a normal
   dependency too, since cleaning writes JPEGs; it was dev-only before.
2. **Our own gate in front of the codecs.** Everything is decided from the bytes before any pixel is
   decoded (`crates/app/src/images/`). The JPEG marker walk is ours: about 230 lines in
   `jpeg/walk.rs`, reading the frame header and counting scans.
3. **Output.** Always 8-bit RGB or RGBA (`Picture`). JPEG grey (L8) is repeated into RGB; PNG 16-bit
   samples are rounded to 8 bits as `round(v / 257)`. The import command is not in this decision.
4. **Cleaning before keeping.** Every picture is cleaned before it is stored (`images::ingest`,
   mechanics in [pictures.md](../architecture/pictures.md)): orientation applied, longest side at
   most 4096, only an RGB colour profile kept, output within the 8 MiB limit. Reasons: the picture
   must show the right way up; the 4096 side and the 8 MiB limit bound the vault's size; GPS
   positions and names must not reach the vault; the profile is kept only so colours stay right.

## Why not `image`

`image` 0.25.10 with its `png`, `jpeg` and `webp` features brings more than the gate needs. Lines of
`.rs` and `unsafe` lines on the lock:

| Package | Lines | Unsafe | Note |
|---|---|---|---|
| `moxcms` 0.8.1 | 42,813 | 344 | colour transforms; the gate never builds one |
| `pxfm` 0.1.30 | 102,970 | 224 | maths, used only by `moxcms` |
| `zune-jpeg` 0.5.15 | 9,737 | 79 | wrong pixels, see below |
| `zune-core` 0.5.4 | 3,282 | 0 | used by `zune-jpeg` |
| `image` 0.25.10 | 37,680 | 6 | the wrapper |

Together 196,482 lines and 653 unsafe lines. The set chosen adds 22,945 lines and 17 unsafe lines
(`image-webp` 0, `jpeg-decoder` 16, `byteorder-lite` 1, `quick-error` 0).

`zune-jpeg` 0.5.15 decoded 200 of 2,581 test pictures wrong (mean error above 6 levels) against
libjpeg; `jpeg-decoder` 0.3.2 decoded all 2,581 within the same bound. The failures were on
non-interleaved scans (and their restart-marker variants). The app re-encodes what it decodes, so a
wrong decode would be stored for good. Pillow (libjpeg-turbo) was the reference for both.
`zune-jpeg` 0.5.17 was too young (2026-12-16) to be eligible on 2026-12-22.

In a prototype, PNG and WebP output matched `image` within one level (16-bit rounding was the only
difference), so the switch costs no visible quality.

## Licences

All on `deny.toml`'s allow-list but one: `jpeg-encoder` is `(MIT OR Apache-2.0) AND IJG`. A
`[[licenses.exceptions]]` entry allows IJG for that crate only, not in the global list. IJG is free
for any use, and its duties apply now because the shipped `jpeg-decoder` carries IJG-derived code:
the binary must say "based in part on the work of the Independent JPEG Group", keep the no-warranty
text, and not use IJG's name for publicity. The notices entries and that sentence ship with this
change; they were added by pull request 92, now in the base branch.

Borrowed code not stated in the licence files (checked by reading, see `LICENCES.md`):
`jpeg-decoder` derives its colour formula from libjpeg-turbo (IJG); `image-webp` has code based on
libwebp and follows RFC 6386 (both BSD-3-Clause). Their notice texts ship in the same generated
notices file. `byteorder-lite` is `Unlicense OR MIT` (MIT chosen); `image-webp`, `jpeg-decoder` and
`quick-error` are MIT or Apache-2.0; `png` was already shipped.

## Vetting

`cargo vet --locked` passes with five new exemptions, approved by the owner on 2026-12-22:
`image-webp` 0.2.5, `byteorder-lite` 0.1.0, `quick-error` 2.0.1, `jpeg-decoder` 0.3.2
(`safe-to-deploy`) and `jpeg-encoder` 0.7.1 (`safe-to-deploy`; it was `safe-to-run` while dev-only).
`png` already had one. The exemption count in `quality/budget.toml` is 512.

Checked: no `build.rs`, no network, process or environment access in these crates; no RUSTSEC
advisory. `jpeg-decoder`'s SSSE3 code was read and is compiled out; `image-webp` has no `unsafe`.

## Guards

- **Input.** Over 25 MiB, markup (after an optional BOM), or a format not known from the magic
  bytes: refused.
- **Decoded size.** Source buffer plus 8-bit copy, checked arithmetic, before allocation: over 160
  MiB refused. Copies only for 16-bit samples and grey expanded to RGB.
- **JPEG.** Refused from the markers before decoding: 12-bit, arithmetic, lossless, hierarchical,
  component counts other than 1 or 3 (four components are reported as CMYK); over 100 scans; a size
  over 160 MiB; progressive output plus coefficients over 400 MiB (coefficients at 2 bytes each,
  over whole MCUs). The 400 MiB budget counts only that output and those coefficients: a 6000 by
  7600 4:4:4 progressive file (1.1 MB) peaked at 542 MB in 0.6 s, because the decoder keeps other
  buffers. No end-of-image marker: truncated, refused. Progressive files are accepted. Only 8-bit
  RGB and grey output; no colour transform is set by hand.
- **PNG.** The `png` allocation limit is 160 MiB. Text and iCCP chunks are skipped unread
  (`set_ignore_text_chunk`, `set_ignore_iccp_chunk`); cleaning reads the profile with its own limit.
  Palettes, low bit depths and transparency are expanded by the decoder (`EXPAND`); 16-bit samples
  are rounded by us. APNG (`acTL`) is refused.
- **WebP.** Memory limit 160 MiB, covering metadata chunks. Lossy, lossless and alpha accepted;
  animation refused.
- **Messages.** Decoder error texts are dropped; refusals are fixed strings with no file name,
  content or path.

## Known risk

`image-webp` issue 197: lossless Huffman groups are not covered by any limit in that crate. Release
build, repeated runs differ: a 5.0 MB crafted file peaked at about 690 MB in 0.5 to 0.8 s; a 25.5 MB
one at about 870 MB in 0.9 to 1.4 s. The gate's size check reads the header only and cannot see the
groups. The owner accepted this for now. Remove this entry when the upstream issue is fixed.

## Tests

Expected pixels come from the source formula, never from the decoder under test.
The decompression bombs and declared-size refusals are tested and kept.

## Consequences

- `wa-app` is the only crate that depends on these codecs; the gate is the only route from picked
  bytes to decoded pixels.
- Look again at `zune-jpeg` in 2027: it may then pass the corpus and its bug may be closed;
  switching costs one module, and the marker walk stays.
- A decoder security fix follows the high or critical exception in ADR 0007.

## Picking a file (`image.pick`)

- Desktop: the dialog plugin shows the picker from Rust. `pick_image/read.rs` checks the metadata
  (regular files only, 25 MiB), then reads at most 25 MiB + 1 and refuses a length that changed.
  The kind is the gate's `recognise` (magic bytes, markup refused), never the file name.
- Window: the metadata is read before the open. A file swapped for a pipe in between would make
  the open wait for a writer. Closing it needs a non-blocking open. The constant is behind
  rustix's `fs` feature (not enabled), and macOS has no rustix; so it is stated here, not closed.
- Android: `tauri-plugin-fs` 2.7.1 (already in `Cargo.lock` through the dialog plugin) is a
  dependency for Android only. Rust opens the content address through the plugin's descriptor
  call: no copy, no base64, no webview permission (`capabilities/default.json` unchanged, tested).
  Untested on a phone: that call ignores a provider's start offset and length, and a slow
  cloud-backed file blocks its thread with no time limit.
- The picked bytes live in the open vault's state under a random token, one at a time
  (`session/picked.rs`). A lock, a forget, a recovery, a cancel or the next pick drops them.
  The vault is checked before and after the dialog; no session lock is held while it runs.
