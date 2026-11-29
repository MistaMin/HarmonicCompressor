# Third-party notices

Harmonic Compressor source is MIT licensed (`LICENSE`, copyright Marcos Quirino Deida).
Compiled-binary terms are in `LICENSE-BINARIES.txt`. Third-party components retain their own
terms; full licence texts are included in `Licenses/third-party/`.

Since 1.6.0 the binaries are built from the Rust crate in `plugin/`:

| Component | Use | License notice |
|---|---|---|
| OpenPluginSDK (`openplugin`, `openplugin-core`, `openplugin-dri`, `openplugin-dsp`, `openplugin-host`, `openplugin-targets`) | Plugin framework, format shells, editor hosting, meters | MIT or Apache-2.0; `Licenses/third-party/OpenPluginSDK-LICENSE-MIT.txt`, `OpenPluginSDK-LICENSE-APACHE.txt`, `Apache-2.0.txt` |
| GoodLookinDri (`goodlookindri`, `goodlookindri-shell`) | Portable text cache and bundled open-licence fonts (Windows and Linux) | MIT; `Licenses/third-party/GoodLookinDri-LICENSE.txt` |
| Inter (The Inter Project Authors) | Editor lettering on Windows and Linux | SIL Open Font License 1.1; `Licenses/third-party/Inter-OFL-1.1.txt` |
| Source Sans Pro (Adobe Systems Incorporated) | Embedded fallback lettering via GoodLookinDri (Windows and Linux; Reserved Font Name "Source") | SIL Open Font License 1.1; `Licenses/third-party/SourceSansPro-OFL-1.1.txt` |
| Rust standard library | Runtime and standard library | MIT or Apache-2.0; `Licenses/third-party/Apache-2.0.txt` |
| VST 3 SDK (Steinberg) | VST3 format (macOS, Windows, Linux) | MIT; `Licenses/third-party/VST3-SDK-LICENSE.txt` |
| AudioUnitSDK (Apple) | Audio Unit format (macOS only) | Apache-2.0; `Licenses/third-party/AudioUnitSDK-LICENSE.txt` |
| CLAP | Plugin interface (macOS, Windows, Linux) | MIT; `Licenses/third-party/CLAP-LICENSE.txt` |
| LV2 | Plugin interface (implemented in OpenPluginSDK; no LV2 source is distributed) | ISC, lv2plug.in |
| AAX SDK (Avid) | AAX Native format (macOS only) | Avid AAX Developer Agreement / SDK License; `Licenses/third-party/AAX-SDK-LICENSE.txt` |
| Rust crates linked across macOS, Windows and Linux: `ahash`, `allocator-api2`, `cfg-if`, `fontdue`, `hashbrown`, `itoa`, `log`, `memchr`, `num-complex`, `num-integer`, `num-traits`, `once_cell`, `primal-check`, `rustfft`, `serde`, `serde_core`, `serde_json`, `strength_reduce`, `transpose`, `ttf-parser`, `zerocopy`, `zmij` | Support, DSP and font rasterization | MIT or Apache-2.0 (`fontdue` also Zlib; `memchr` Unlicense or MIT; `zerocopy` also BSD-2-Clause; `zmij` MIT); texts in `Licenses/third-party/Rust-crates-LICENSES.txt` |
| Rust crates linked on Linux: `bitflags`, `gethostname`, `linux-raw-sys`, `rustix`, `x11rb`, `x11rb-protocol` | X11 editor windowing and Linux system calls | MIT or Apache-2.0 (`gethostname` Apache-2.0; `linux-raw-sys` and `rustix` also Apache-2.0 WITH LLVM-exception); texts in `Licenses/third-party/Rust-crates-LICENSES.txt` and `Apache-2.0.txt` |
| Compile-time procedural macros: `proc-macro2`, `quote`, `serde_derive`, `syn`, `unicode-ident` | Build-time serialization derives | MIT or Apache-2.0 (`unicode-ident` also Unicode-3.0); texts in `Licenses/third-party/Rust-crates-LICENSES.txt` |

The list of crates is what `cargo tree -e normal` shows for `plugin/` on each target;
`plugin/Cargo.lock` pins their versions. The OpenPluginSDK revision of each release build is
recorded in its QA folder.

The source of 1.5.3 and earlier (`Source/`, `CMakeLists.txt`) is kept in the repository and uses:

| Component | Use | License notice |
|---|---|---|
| JUCE | Plugin framework and format wrappers | `Licenses/third-party/JUCE-LICENSE.md` |
| GoodLookinUI | Interface toolkit | `Licenses/third-party/GoodLookinUI-LICENSE.txt` |
| clap-juce-extensions | CLAP wrapper | `Licenses/third-party/clap-juce-extensions-LICENSE.md` |

The AAX SDK implementation is not distributed in this repository. AAX and Pro Tools
are trademarks of Avid Technology, Inc. PACE signing does not grant a license to
redistribute the SDK. VST is a registered trademark of Steinberg Media Technologies GmbH.
Audio Units and macOS are trademarks of Apple Inc. Source is a trademark of Adobe Systems
Incorporated in the United States and/or other countries. Windows is a trademark of Microsoft
Corporation. Linux is the registered trademark of Linus Torvalds in the U.S. and other countries.
