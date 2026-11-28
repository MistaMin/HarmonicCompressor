# Harmonic Compressor 1.6.0 release status

Status: macOS 1.6.0 built, signed, notarized and verified on 2026-11-28 as a single `.pkg` (no ZIP).
**Not published:** no tag, no GitHub release, nothing staged for the Plugin Manager. Release text:
`Docs/RELEASE_1.6.0.md`. Ledger and evidence: `qa/2026-11-27-release-1.6.0/`; the port's own QA:
`qa/2026-11-26-rust-port/`.

## Verified

- Universal arm64/x86_64, macOS 11.0 minimum, VST3, AU, CLAP, LV2, AAX; no Standalone.
- Built from commit `1fa1b11` (clean worktree) on OpenPluginSDK `main` `247999b`, on 2026-11-28. It
  replaces the build of 2026-11-27 (same plugin source, the SDK's earlier `main` plus the two fixes that
  are now merged); every check here was run again on the new files.
- Test list on that commit: full tier 6 of 6 passed (realtime lint, clippy, tests, soak, strict fuzz,
  benchmark against the baseline). The soak at 200 seeds is running on it (it passed
  on the same plugin source on 2026-11-27).
- Developer ID signatures with hardened runtime on every format; AAX PACE-signed (product GUID
  `56C67100-D558-11F1-804C-005056928F3B`, as 1.5.3).
- Installer signed with Developer ID Installer, notarized (submission
  `4079a940-8659-4736-a276-9e9f7d5c3d4b`, Accepted), stapled, Gatekeeper accepted.
- The installer's payload is identical to the validated bundles.
- On those bundles: clap-validator 34 passed, 0 failed, 0 warnings; pluginval VST3 strictness 10 with
  editor tests SUCCESS; `lv2_validate` 0 errors; AAX Validator 2024.6 on the PACE-signed AAX: 2 of 6 tests
  passed and 4 are queued again (another validator on the machine cancelled them).
- On the same source under a test identity: auval and pluginval AU SUCCESS; REAPER 7.80 AU, VST3, CLAP
  and LV2 9/9 each; external sidechain in REAPER in all four.
- `Harmonic-Compressor-1.6.0-macos.pkg`: 14,413,843 bytes, SHA-256
  `3a5d3e474a4f4c95d9cafb1cf665b47061561951263354e2b565058e21a5e276`.

## Not done

- Pro Tools (AAX in a host, its key input), Logic, Studio One, OpenGrid9.
- auval and hosts under the shipped AU code; an upgrade install over 1.5.3; an LV2 session of 1.5.x.
- VoiceOver pass; editor timings on a quiet machine.
- Windows and Linux builds. The workflow that builds, tests and packs them on GitHub runners exists
  (`.github/workflows/native-builds.yml`), but the editor is compiled on macOS only so far; they wait
  for its second drawing backend.
- Publishing: tag `v1.6.0`, GitHub release, `Release Binaries/` with `RELEASE-READY`, Plugin Manager
  upload (`upload_release_binaries.sh`, run by the owner in their own Terminal), repository page check.
