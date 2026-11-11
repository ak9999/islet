# Progress log

## M0 — Skeleton & toolchains (2026-11-11)

**Done**
- Workspace per PLAN.md §4: `game-core`, `game-data` (both `no_std`),
  `platforms/desktop` (macroquad), `tools/assetc` (stub), `xtask`;
  `platforms/gba` as a separate nightly workspace on agb 0.25.0 (from the
  official template).
- Pinned toolchains: stable 1.99.1 (root), nightly-2026-09-15 (GBA). See D-001
  for why the nightly is older.
- `game-core` guardrails: `#![no_std]`, `deny(clippy::float_arithmetic)`,
  `deny(panic/unwrap/expect)`, `forbid(unsafe_code)`, a compile-time
  `size_of::<Game>() < 24 KB` assertion, and screen/room layout assertions.
  Checked that a float, and then a `std` import, really fail the build.
- Test pattern defined in core (`test_pattern::RECTS`) and drawn by the
  desktop/web frontend at ×4 with integer-scale letterboxing; the GBA shows the
  core's backdrop colour (dark blue).
- `cargo xtask`: `check`, `assets`, `run`, `web`, `windows`, `gba`,
  `gba-run`, `dist`.
- CI workflow (`.github/workflows/ci.yml`): `xtask check` on Linux; release
  builds on Windows and macOS (universal binary via `lipo`). Not yet run, because
  the repo has no GitHub remote.

**Verified**
- `cargo xtask check` passes.
- Desktop: screenshot via `ISLET_SCREENSHOT` shows the pattern the right way up.
- Web: `dist/web` served locally and screenshotted in headless Chrome.
- GBA: `dist/islet.gba` boots in mGBA (Flatpak) and logs
  `islet: game-core linked, data format v0`. The human confirmed the dark blue
  screen.
- Windows: `dist/islet-windows-x86_64.zip` holds a PE32+ GUI `.exe`
  (cross-linked with zig). `cargo xtask windows --run` runs it under Wine
  (Flatpak), and its screenshot matches the native one.

**Deferred / open**
- macroquad audio off until M8 (D-004).
- CI has never run: needs a GitHub remote (the human's call).

**Manual play-test notes**
- None yet (no gameplay in M0).
