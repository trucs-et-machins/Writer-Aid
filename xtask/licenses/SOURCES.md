# Sources of the licence texts in `xtask/licenses/`

Each text is copied byte for byte from its origin, except where a row says otherwise.
Git commits are pinned; release files are named by version. Fetched on 2026-12-22.

| File | Project | Origin (URL, commit or version) |
|---|---|---|
| `BSL-1.0.txt` | Boost Software License 1.0 | crate `error-code` 3.4.0, `LICENSE` (fetched 2026-12-27) |
| `borrowed/libwebp-COPYING.txt` | libwebp | https://raw.githubusercontent.com/webmproject/libwebp/37320ddc005584cc1f6d9ba0cc9fded855f39250/COPYING |
| `borrowed/rfc6386-section-20.26.txt` | RFC 6386 (VP8), November 2011 | https://www.rfc-editor.org/rfc/rfc6386.txt, lines 16815-16862 (page headers and footers kept) |
| `borrowed/chromium-LICENSE.txt` | Chromium | https://raw.githubusercontent.com/chromium/chromium/f7a5023cd199da839b718ffc2c6aede1ebcf8377/LICENSE |
| `borrowed/stb-MIT.txt` | stb (Sean Barrett) | https://raw.githubusercontent.com/nothings/stb/21866938dc8288aec83f31bb02e655a0d3847cd7/stb_image.h, lines 7777-7792 |
| `borrowed/ijg-LEGAL-ISSUES.txt` | Independent JPEG Group, release 9f | https://www.ijg.org/files/jpegsrc.v9f.tar.gz, `jpeg-9f/README`, lines 100-155 |
| `borrowed/oxipng-LICENSE.txt` | oxipng | https://raw.githubusercontent.com/shssoichiro/oxipng/9c2238201818c30dfadd51bdeba4acf5b48e4b52/LICENSE |
| `borrowed/libjpeg-turbo-jdcolext-header.txt` | libjpeg-turbo, `src/jdcolext.c` | https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/a09e1684e478f24a7d37b2413e4e4367b0157541/src/jdcolext.c, lines 3-9 |
| `installer/webview2-LICENSE.txt` | Microsoft WebView2 1.0.3650.58 | https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/1.0.3650.58, member `LICENSE.txt` |
| `installer/webview2-NOTICE.txt` | Microsoft WebView2 1.0.3650.58 | same package, member `NOTICE.txt` |
| `installer/nsis_tauri_utils-LICENSE_MIT.txt` | nsis-tauri-utils 0.5.3 | https://raw.githubusercontent.com/tauri-apps/nsis-tauri-utils/nsis_tauri_utils-v0.5.3/LICENSE_MIT |
| `installer/nsis-CPL-1.0.txt` | NSIS, LZMA exception | https://nsis.sourceforge.io/License (MediaWiki oldid 23142). From "Common Public License version 1.0" to the end of the LZMA exception; converted from HTML to text, so line breaks follow the page |
| `installer/nsis-lzma-source.txt` | NSIS 3.13 | Our wording. Source: https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13-src.tar.bz2/download, `Source/clzma.cpp` |
| `installer/jackson-databind-NOTICE.txt` | jackson-databind 2.15.3 | https://repo1.maven.org/maven2/com/fasterxml/jackson/core/jackson-databind/2.15.3/jackson-databind-2.15.3.jar, member `META-INF/NOTICE` |
| `installer/jackson-core-NOTICE.txt` | jackson-core 2.15.3 | https://repo1.maven.org/maven2/com/fasterxml/jackson/core/jackson-core/2.15.3/jackson-core-2.15.3.jar, member `META-INF/NOTICE` |
| `installer/jackson-core-FastDoubleParser-LICENSE.txt` | jackson-core 2.15.3 (FastDoubleParser) | same jar, member `META-INF/FastDoubleParser-LICENSE` |
| `installer/jackson-core-FastDoubleParser-NOTICE.txt` | jackson-core 2.15.3 (FastDoubleParser) | same jar, member `META-INF/FastDoubleParser-NOTICE` |
| `installer/jackson-core-bigint-LICENSE.txt` | jackson-core 2.15.3 (bigint) | same jar, member `META-INF/bigint-LICENSE` |
| `installer/apache-2.0.txt` | Apache Software Foundation | https://www.apache.org/licenses/LICENSE-2.0.txt (no version) |
| `installer/wix-3.14.1-LICENSE.txt` | WiX Toolset 3.14.1 (commit b40e9a32c24033e11b77baf2c91a704382f898ed), fetched 2026-12-22 | https://raw.githubusercontent.com/wixtoolset/wix3/b40e9a32c24033e11b77baf2c91a704382f898ed/LICENSE.TXT |
| `installer/wix-3.14.1-source.txt` | Our wording | Source: the release asset `wix-3.14.1-source.zip`, built from the same commit (`release.yml`) |
| `installer/android-libraries.txt` | Android app libraries | Our list of names and versions from the app's package list. No single origin URL |
| `rust/MIT.txt`, `rust/Apache-2.0.txt`, `rust/Unicode-3.0.txt` | Rust 1.100.0, `share/doc/rust/licenses` | Toolchain 1.100.0, channel manifest https://static.rust-lang.org/dist/channel-rust-1.100.0.toml (rust-docs). Not in the `minimal` profile, so kept here. The MIT copyright holder is the constant `HOLDER` in `licenses_rust.rs`. `rust/COPYRIGHT-holder.txt` is the line copied from the toolchain's `COPYRIGHT.html` (`share/doc/rust`), and a test checks the constant against it. The origin has no year, so the year placeholder is replaced at generation time |

Rust standard library packages are read at generation time from the toolchain in use (`rustc --print sysroot`, `lib/rustlib/src/rust/library/vendor`). Packages with no licence file use the standard text of their `license` field.
