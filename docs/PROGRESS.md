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

## M1 — Core loop and movement (2026-11-11)

**Done**
- `game-core` modules:
  - `fx`: 24.8 fixed-point, saturating;
  - `input`: `Buttons` in GBA bit order, edge detection, opposite-direction
    cancel, text names;
  - `rng`: xorshift32;
  - `hash`: FNV-1a;
  - `world`: tile ids and flags, `Room` built from ASCII art at compile time,
    the hard-coded 15×9 `TEST_ROOM`;
  - `player`: 8-direction movement, 4-direction facing, wall sliding, corner
    nudge;
  - `view`: `FrameView`, `SpriteCmd`, `BgLayer`, `HudState`, 64-sprite cap;
  - `replay`: replay text format and player.
- `Game::tick(Buttons)`, `Game::frame()`, `Game::state_hash()`. The
  `size_of::<Game>() < 24 KB` compile-time assertion is still in place.
- Desktop draws `FrameView` with placeholder rectangles (tiles, a player that
  faces and bobs, HUD hearts). Keyboard mapping is in DESIGN.md. F1 shows the
  hitbox. Replay, record, screenshot and seed hooks use environment variables.
- GBA reads its buttons and ticks the game. It still only shows the backdrop;
  real rendering is M4.
- `xtask gba-replay`; GBA clippy now covers all features.

**Verified**
- `cargo xtask check` passes: 29 unit tests, 3 replay/integration tests.
- Golden replay `m1_walk.replay` (740 ticks). It covers walls, diagonal
  sliding, pushing against rocks, and nudging through the one-tile gap. Its
  hash is 0x8fb5c145 in the tests, in the desktop build (`ISLET_REPLAY`) and
  on the GBA in mGBA (`xtask gba-replay`).
- Random-input runs (8 seeds × 20,000 ticks) never put the player inside a
  wall or outside the room.
- Desktop and browser screenshots show the room and player correctly.
- Recording round-trips: replay → record gives the same runs and hash.

**Deferred / open**
- **"Feels right" needs a human play-test.** The speed (1.25 px/tick) and nudge
  distance (6 px) are educated guesses (D-011).
- GBA shows no room or player yet (M4).

**Manual play-test notes**
- Waiting for the human's play-test.
