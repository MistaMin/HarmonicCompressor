Harmonic Compressor 1.6.0 is the plugin rebuilt in Rust on OpenPluginSDK, with new PPM, RMS and VU meters, controls in whole steps, and an external sidechain in every format. It keeps its name and identifiers, so sessions, presets and automation of 1.5.x load.

## What is new

- **Meters:** PPM in dBFS (IEC 60268-10 Type I, the default), RMS over 300 ms in dBFS, or VU (IEC 60268-17, 0 VU = -18 dBFS). The selector is on the input meter and the choice is saved with the session. Meter readouts, the gain-reduction readout and the gain on the AUTO GAIN key are whole numbers.
- **Whole steps:** Threshold, Ratio, Knee, Makeup, Input and Output Gain, the four harmonics and the transient Attack and Sustain move in whole dB, ratios and percent. A session keeps its 1.5.x values until the control is moved. Attack and Speed below 1 ms read in microseconds; hosts get Mix in percent and the times with their unit.
- **External sidechain in every format.** The Audio Unit has its second input ("Sidechain") from the start, so a host that only looks for it offers it.
- **Windows and Linux builds** with the full editor via a portable software drawing backend (Inter lettering, SIL Open Font License 1.1).
- **The editor** uses no CPU while nothing moves, and with the editor closed the meters cost nothing. Screen readers get every control's name and value. The smallest text is 8 pt. Menus open inside the plugin window.

## Sound

- At 1x oversampling 1.6.0 sounds the same as 1.5.3: in 41 test cases (every model, automation, harmonics, sidechain, transient designer, Auto Gain, Delta) the difference is below -115 dB.
- 2x, 4x and 8x use new anti-alias filters (a Kaiser FIR for Lin Phase, a minimum-phase FIR for Min Phase) and sound slightly different from 1.5.3. Reported latency: 0 at 1x; 3, 4 and 5 samples at 2x, 4x and 8x Min Phase; 65, 71 and 73 samples in Lin Phase.
- The plugin reports a 0.7 s tail (the harmonics' DC blocker) instead of none.

## Sessions from 1.5.x

VST3, AU, CLAP and AAX sessions load with every value, including the per-model memory. Three things do not carry over:

- Automation of the VST3 host bypass recorded with 1.5.x does not replay (the bypass parameter has a new identifier).
- An LV2 host session saved with 1.5.x is not expected to restore its settings: the LV2 version now has control ports. This was not tested.
- The AAX has no AudioSuite version. Its control-surface page table is generated from the parameter list.

## Download and install

### macOS (11 or later, universal Apple silicon and Intel)

Run `Harmonic-Compressor-1.6.0-macos.pkg`. It installs:

- VST3 to `/Library/Audio/Plug-Ins/VST3`;
- AU to `/Library/Audio/Plug-Ins/Components`;
- CLAP to `/Library/Audio/Plug-Ins/CLAP`;
- LV2 to `/Library/Audio/Plug-Ins/LV2`;
- AAX to `/Library/Application Support/Avid/Audio/Plug-Ins`;
- the manual and licences to `/Library/Application Support/Harmonic Compressor`.

An earlier version is replaced in place. The installer is signed with a Developer ID, notarized by Apple and stapled. Every plug-in is Developer ID signed with the hardened runtime, and the AAX is PACE Eden signed for Pro Tools.

### Windows (10 or later, 64-bit x64)

Run `Harmonic-Compressor-1.6.0-windows-x64-setup.exe` (currently unsigned). It lets you choose and installs:

- VST3 to `C:\Program Files\Common Files\VST3\Harmonic Compressor.vst3`;
- CLAP to `C:\Program Files\Common Files\CLAP\Harmonic Compressor.clap`;
- LV2 to `C:\Program Files\Common Files\LV2\HarmonicCompressor.lv2`;
- the manual and licences to `C:\Program Files\OpenGrid\Harmonic Compressor`.

### Linux (64-bit x86_64, X11/Xwayland)

Extract `Harmonic-Compressor-1.6.0-linux-x86_64.tar.gz` (broad compatibility, glibc 2.35+) or `Harmonic-Compressor-1.6.0-linux-x86_64-omarchy.tar.gz` (native Omarchy / Arch build, glibc 2.44+). Each contains:

- `usr/lib/vst3/Harmonic Compressor.vst3` (copy to `~/.vst3` or `/usr/lib/vst3`);
- `usr/lib/clap/Harmonic Compressor.clap` (copy to `~/.clap` or `/usr/lib/clap`);
- `usr/lib/lv2/HarmonicCompressor.lv2` (copy to `~/.lv2` or `/usr/lib/lv2`);
- the manual and licences under `usr/share/doc/harmonic-compressor`.

No Standalone app is included on any platform.

## Checks this build passed

- **macOS (universal arm64 + x86_64):**
  - The plugin's full test list on `1fa1b11`: realtime lint, clippy, unit tests, the full conformance kit at every sample rate from 22.05 to 384 kHz, host-behaviour tests, a soak over 200 seeds (6923 s, PASSED), strict fuzzing and a benchmark against the stored baseline.
  - On the installer's own plug-in copies:
    - clap-validator 0.4.1: 34 passed, 0 failed, 0 warnings, 10 skipped.
    - pluginval 1.0.4, VST3, strictness 10, with the editor tests: SUCCESS.
    - `lv2_validate`: 0 errors.
    - Avid AAX Validator 2024.6 on the PACE-signed AAX: 6 of 6 PASS (one warning: gaps between the algorithm context fields, which may matter on older hosts).
  - On the same source under a test identity:
    - auval and pluginval (AU, strictness 10): SUCCESS; auval lists two input buses, the second named "Sidechain".
    - REAPER 7.80 with AU, VST3, CLAP and LV2: 9 of 9 checks each, plus external sidechain ducking in all four formats.
- **Windows x64 (built natively on Windows 11 x64 from `v1.6.0` / `7d00cee`, `rustc 1.100.0`, Inno Setup 6.7.3; also verified on GitHub Actions run `46207878504`):**
  - `cargo test --release` (41 unit tests, conformance, every parameter, host behaviour, 7 meter tests): PASS.
  - pluginval 1.0.4, VST3, strictness 10, with editor tests: SUCCESS.
  - clap-validator 0.4.1: 32 passed, 0 failed, 1 warning (scan time), 11 skipped.
  - Live Win32 editor window screenshot captured and inspected (150% DPI natively on Windows 11 and 100% DPI on CI).
- **Linux x86_64:**
  - Broad-compatibility archive (`Harmonic-Compressor-1.6.0-linux-x86_64.tar.gz`, `GLIBC_2.35`, built on `ubuntu-22.04` in GitHub Actions run `46207878504`): `cargo test --release` PASS, `lv2_validate` 0 errors among 99 files, `pluginval` strictness 10 SUCCESS, `clap-validator` 34 passed / 0 failed / 0 warnings, live X11 editor screenshot under 24-bit Xvfb inspected.
  - Native Omarchy/Arch archive (`Harmonic-Compressor-1.6.0-linux-x86_64-omarchy.tar.gz`, `GLIBC_2.44`, built natively on Omarchy Linux x86_64 from `v1.6.0` / `7d00cee`, `rustc 1.100.0`): `cargo test --release` PASS, `lv2_validate` 0 errors among 84 files, `pluginval` strictness 10 SUCCESS, `clap-validator` 33 passed / 0 failed / 1 warning (scan time); CLAP and VST3 editors opened and inspected in REAPER 7.86 on Linux.

## Known limits

- Not tested interactively with this version: Pro Tools (the macOS AAX passed Avid's validator; its key input was not exercised in a host), Logic, Studio One, Windows DAWs, Linux LV2 in Ardour, and an upgrade install over 1.5.3.
- The Windows installer (`-windows-x64-setup.exe`) is unsigned, so Windows SmartScreen may prompt on first run.
- The macOS Audio Unit passed auval under a test code only; on the build machine an older release holds the shipped code.
- The pointer keeps its arrow over the module headers and the curve handles, and the mouse wheel follows the system's scroll direction.
- In the Hyperdrive theme the DELTA key lights in the same cyan as AUTO GAIN.

## Licensing

Harmonic Compressor source code is MIT licensed (copyright Marcos Quirino Deida). Official binaries are freeware under `LICENSE-BINARIES.txt`. Third-party notices and full texts—including OpenPluginSDK (MIT or Apache-2.0), GoodLookinDri (MIT), Inter and Source Sans Pro fonts on Windows and Linux (SIL Open Font License 1.1), Apache License 2.0, format SDKs (VST 3 MIT, AudioUnitSDK Apache-2.0, CLAP MIT, LV2 ISC, AAX SDK), and linked Rust crates—are included in `THIRD_PARTY_LICENSES.md` and `Licenses/third-party/`.

## Files

- `Harmonic-Compressor-1.6.0-macos.pkg` (14,417,429 bytes) and `.sha256`
- `Harmonic-Compressor-1.6.0-windows-x64-setup.exe` (3,336,380 bytes, built natively on Windows 11) and `.sha256`
- `Harmonic-Compressor-1.6.0-linux-x86_64.tar.gz` (7,908,399 bytes, glibc 2.35+) and `.sha256`
- `Harmonic-Compressor-1.6.0-linux-x86_64-omarchy.tar.gz` (8,177,909 bytes, native Omarchy/Arch build, glibc 2.44+) and `.sha256`
- `HarmonicCompressor-1.6.0-User-Manual.pdf` (8,053,684 bytes) and `.sha256`
- `opengrid-manifest.json` (Plugin Manager manifest, schema 2, all three platforms)
