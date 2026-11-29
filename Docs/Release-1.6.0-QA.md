# Harmonic Compressor 1.6.0 release status

Status: macOS universal (`.pkg`), Windows x64 (`-setup.exe`), and Linux x86_64 (`.tar.gz`) built,
verified and published on 2026-11-29 (tag `v1.6.0`, GitHub Release). Release text:
`Docs/RELEASE_1.6.0.md`. Ledger and evidence: `qa/2026-11-27-release-1.6.0/`; the port's own QA:
`qa/2026-11-26-rust-port/`.

## Verified

- **macOS:** universal arm64/x86_64, macOS 11.0 minimum, VST3, AU, CLAP, LV2, AAX; no Standalone.
  - Bundles built from commit `1fa1b11` (clean worktree) on OpenPluginSDK `main` `247999b`, on
    2026-11-28 (commit `3efc181` adds the Windows/Linux software backend cfg-gated off on default
    macOS builds, leaving the macOS code path unchanged).
  - Test list on `1fa1b11`: full tier 6 of 6 passed (realtime lint, clippy, tests, soak, strict fuzz,
    benchmark against the baseline), 200-seed soak passed (6923 s), and Intel-slice tests passed
    under Rosetta. Quick tier also passed on `3efc181`.
  - Developer ID signatures with hardened runtime on every format; AAX PACE-signed (product GUID
    `56C67100-D558-11F1-804C-005056928F3B`, as 1.5.3).
  - Final installer repackaged on 2026-11-29 from those exact validated bundles with the updated
    User Manual PDF and complete third-party licences (including SIL OFL 1.1 and Apache-2.0):
    `Harmonic-Compressor-1.6.0-macos.pkg`, 14,417,429 bytes, SHA-256
    `0e93d8422c42b8d2a03c17dd7c61738aa78faa7992685ef443907fc6aac966d6`, Developer ID Installer signed,
    notarized (submission `3e1b2a83-888f-432d-b49b-e4dff10d603f`, Accepted), stapled, Gatekeeper
    accepted, zero AppleDouble files.
  - On those bundles: clap-validator 34 passed, 0 failed, 0 warnings; pluginval VST3 strictness 10
    with editor tests SUCCESS; `lv2_validate` 0 errors; AAX Validator 2024.6 6/6 PASS on the
    PACE-signed AAX.
  - On the same source under a test identity: auval and pluginval AU SUCCESS; REAPER 7.80 AU, VST3,
    CLAP and LV2 9/9 each; external sidechain in REAPER in all four.
- **Windows x64:** VST3, CLAP, LV2 with portable software editor (Inter and Source Sans Pro, SIL OFL 1.1).
  - Built from commit `3efc181` on OpenPluginSDK `main` `247999b` (GitHub Actions run `46207878504`,
    `windows-2022`; also built and validated natively on Windows 11).
  - `cargo test --release` (41 unit tests, conformance, every_param, host_behaviour, 7 meter tests):
    PASS; pluginval VST3 strictness 10 with editor tests SUCCESS; clap-validator 32 passed, 0 failed,
    1 warning (scan time); live Win32 editor screenshot inspected.
  - `Harmonic-Compressor-1.6.0-windows-x64-setup.exe` (unsigned): 3,333,950 bytes, SHA-256
    `8b28c4c1c5f5625e2b7a4a254a0334a88186bab5c67f30df9a8fee91c6ba8f97`.
- **Linux x86_64:** VST3, CLAP, LV2 with portable software editor (`GLIBC_2.35`, X11/Xwayland).
  - Built from commit `3efc181` on OpenPluginSDK `main` `247999b` (GitHub Actions run `46207878504`,
    `ubuntu-22.04`; also built, validated and opened in REAPER 7.86 CLAP/VST3 natively on x86_64 Linux).
  - `cargo test --release` PASS; `lv2_validate` 0 errors among 99 files; pluginval VST3 strictness 10
    with editor tests SUCCESS; clap-validator 34 passed, 0 failed, 0 warnings; live X11 editor
    screenshot inspected.
  - `Harmonic-Compressor-1.6.0-linux-x86_64.tar.gz`: 7,908,399 bytes, SHA-256
    `74cc1843eb6c106d2f19bf883ec1f6a38a399319aa71872dd71683d1ef2c37f0`.

## Not done

- Pro Tools (AAX in a host, its key input), Logic, Studio One, OpenGrid9, Windows DAWs interactively,
  Linux LV2 in Ardour.
- auval and hosts under the shipped AU code; an upgrade install over 1.5.3; an LV2 session of 1.5.x.
- Windows code signing for `-windows-x64-setup.exe`.
- VoiceOver pass; editor timings on a quiet machine.
- Plugin Manager SFTP upload (`upload_release_binaries.sh`, run by the owner in their own Terminal).
