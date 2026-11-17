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

## M2 — Asset pipeline and real art (2026-11-11)

**Done**
- `tools/assetc` (library + CLI):
  - `compose`: vendor packs → curated `assets/src/` images, as recorded in
    `assets/compose.toml`;
  - `build`: validates against the GBA rules, then generates game-data, the
    desktop atlas and the GBA PNGs;
  - `check`: fails if generated files are stale.
- GBA validation:
  - tileset size is a multiple of 16; sprite frames use GBA shapes;
  - no semi-transparent pixels;
  - at most 15 colours per 8×8 block;
  - background colour sets pack into at most 16 palettes;
  - each sprite palette group has at most 15 colours, and there are at most 16 groups;
  - names are valid, unique constants; animation frames exist; ticks are 1..=255;
  - at most 256 metatile ids.

  Every problem is reported, each naming the tile and pixel position.
- Curated art (Ninja Adventure, CC0):
  - overworld tileset: grass and 4 variants, flowers, bush, boulder, stone,
    a 2×2 tree;
  - player: the "Boy" sheet with 8 animations (idle and walk for 4 facings).
- `game-core` uses the generated tile ids, collision flags and animation
  tables. The test room keeps M1's collision layout, with decoration added.
- Desktop and web draw from the generated atlas (embedded in the binary).
- `xtask assets [--compose]`; `xtask check` now includes `assetc check`.

**Verified**
- `cargo xtask check` passes. New tests: 8 assetc validation/determinism
  tests and 6 image/palette unit tests; core now has 32 unit tests.
- Broken-image acceptance: with 16 extra colours injected into the real
  ROCK tile, `cargo xtask assets` fails with "tile `ROCK` (cell 9 at 16,16):
  the 8×8 block at (16,16) has 21 colours; the GBA allows 15 per 8×8 block"
  and writes nothing.
- Determinism acceptance: `cargo xtask assets --compose` run twice after
  committing leaves `git status` clean.
- The M1 replay produces the same positions and facings as in M1 (trace diffed).
  The golden hash changed to 0x09c07ca5 only because tile ids and animation
  state are part of the hash. The GBA matches it (`xtask gba-replay`).
- Desktop and headless-Chrome screenshots show the real art; walk frames are
  correct for each facing.

**Deferred / open**
- The GBA still shows only the backdrop. Rendering `gfx/` is M4 (D-018).
- The HUD is still placeholder rectangles (M6). Sounds aren't in the manifest
  yet (M8).

**Manual play-test notes**
- Waiting for the human's play-test of M1 movement feel and M2 art.

## M3 — Rooms, maps and transitions (2026-11-14)

**Done**
- assetc compiles Tiled maps (ground/detail/collision/entities layers; spawn
  and warp objects) into `game_data::maps`. It also generates the Tiled tilesets
  (`assets/maps/tilesets/*.tsj`, with tile names) and an editor-only collision
  tileset. Map errors are reported with the cell or object position.
- New art: dirt paths, a 4×3 house with a door, and an interior tileset (wooden
  floor, walls).
- Maps: `OVERWORLD` (4×4 rooms, village with a house, a road, forests,
  meadows, rocks), `HOUSE` (interior), `TESTROOM` (the M1 room, for the
  movement replay). Drafts are in `assets/maps/drafts/`; `tools/mapdraft.py`
  converts them.
- Core: rooms have per-cell flags; collision across room edges; scrolling
  room transitions as in Link's Awakening; warps with fade out and fade in; new
  games start at the manifest's start spawn; `#! start MAP SPAWN` in replays.
- Desktop: two background layers during scrolls, the fade overlay, and the
  `ISLET_SCREENSHOT_TICK` / `ISLET_FAST` hooks.

**Verified**
- Acceptance: `tests/tour.rs` walks through all 16 overworld rooms, into the house
  and back out (4,346 ticks), using a path-finding autopilot. It's recorded as
  the golden replay `m3_tour.replay`.
- The M1 movement replay, now running on the Tiled-built `TESTROOM`, gives the
  same positions as before.
- Screenshots of the tour replay on desktop: a horizontal scroll, a vertical
  scroll, the fade at the house door, and the house interior.

**Deferred / open**
- Tiled isn't installed (no new installs). The maps are Tiled-format and
  will open once the human installs Tiled.

## M4 — GBA canary (2026-11-14)

**Done**
- assetc emits raw GBA graphics (4bpp tiles, palettes, agb wrappers).
- GBA frontend renders `FrameView`: rooms on a 64×64 background with a
  per-cell cache and a write budget, sprites as hardware objects, scroll
  transitions through the scroll registers, a window for the HUD strip, and
  fades through the blend unit. Buttons map one-to-one (same bit order).
- GBA features: `replay-input` (M3 tour as a demo, `ISLET_FREEZE_TICK`),
  `perf` (scanline usage log).
- `tools/gba_snapshot.py` and `cargo xtask gba-snapshot`.

**Verified**
- The whole M3 tour (16 rooms, house and back) runs on the GBA and ends on
  the golden hash 0xabfe6dea, identical to desktop and the tests.
- Full speed: the worst frame during the tour is about 100 of 228 scanlines
  (the first frame of the game is 165).
- GBA screens rebuilt from video memory match desktop screenshots tile for tile
  at a horizontal scroll (tick 150), a vertical scroll (tick 352) and inside the
  house (tick 4281). No visual corruption.

**Deferred / open**
- No HUD on the GBA yet (M6 does both platforms).

## M5 — Combat (2026-11-14)

**Done**
- Sword (A) with a 2-phase arc, shield (B), health in half-hearts, knockback,
  invincibility frames, death and respawn.
- Three enemies with their own AI: Slime (wanders), Beast (lines up, winds up,
  charges, rests), Octopus (walks, aims, shoots rocks). Rocks can be blocked
  with the shield or broken with the sword.
- Drops: hearts and gems; the gem count is in `HudState`.
- Art: enemy sheets, rock, sword (rotated 4 ways with a new `px … rotN`
  compose layer), heart and gem pickups, a defeat puff.
- Enemies placed in 14 overworld rooms; new `ARENA` test map.
- GBA: the replay check covers all golden replays; the demo can play the fight.

**Verified**
- Unit tests for sword damage and knockback, defeat, contact damage with
  invincibility, shield block vs. back turned, pickups, and death and respawn.
- Acceptance: `tests/fight.rs` (a fight bot) clears the arena in 565 ticks,
  ending on half a heart; recorded as `m5_fight.replay`. The GBA reproduces
  all three golden hashes (`cargo xtask gba-replay`).
- Desktop and GBA (rebuilt from VRAM) match during the fight; screenshots show
  the sword, enemies and projectiles.
- The M1 movement replay still traces exactly the same positions.

**Deferred / open**
- The HUD is still placeholder rectangles on desktop and missing on the GBA (M6).
- Enemy balance (speeds, damage, drop rates) is a first guess.

## M6 — UI and story plumbing (2026-11-14)

**Done**
- UI grid (30×20 × 8×8 tiles) built by the core; rendered on desktop and on
  a GBA background.
- HUD: B/A item icons, gem counter, hearts (empty/half/full).
- Dialogue: typewriter text, pages, an NPC (3 villagers + 1 in the house) and
  a signpost; text comes from Tiled `npc`/`sign` objects and is wrapped by
  assetc.
- Title screen, pause/inventory menu with A/B assignment, game over.
- Art: the pack's 8×8 font (recoloured), wooden box frame, hearts, gem,
  sword and shield icons, three villager sprites, signpost tile.
- assetc: `[uiset]`, text table, `npc`/`sign` objects; compose: 8-px cells,
  `tint`, and an error for cells under a `copy` image (that bug hid the sign).

**Verified**
- Acceptance tests (`tests/ui.rs`): read the sign (2 pages, typewriter),
  talk to the 3 villagers (each turns to face you); swap sword and shield
  between A and B and check B now swings and A shields; pause freezes the
  game (player, enemies, HUD) on four different maps.
- Golden replays (4, including `m6_talk`) match on the GBA.
- The GBA screen (rebuilt from VRAM) matches desktop, HUD included.
  Screenshots of the title, dialogue and inventory look right.
- Talk demo on the GBA: no slow frames except the first frame of the game.

**Deferred / open**
- The house could use furniture; NPCs don't walk around yet.

## M7 — Dungeon mechanics (2026-11-14)

**Done**
- A 10-room ruin with small keys and locked doors, chests, push block plus floor
  switch, pits, doors that shut behind you, a one-way shutter mode, the
  grapple (dungeon item), a mini-boss (frog), a boss (cyclops), a heart
  container, and stairs out. The overworld has a ruin entrance.
- Art: dungeon tileset (green stone walls, pits, keyhole door, shutter,
  switch, brazier, chest, stairs, torches), ruin entrance, block, grapple
  head, key and grapple icons, boss sprites (64×64), item pickups.
- assetc: pit/hook tile flags, chest/key_door/shutter/switch/block objects,
  frog/cyclops enemies, automatic persistence-flag numbering, `[messages]`.
- HUD shows the key count in the dungeon; the pause menu got taller for 3 items.

**Verified**
- Acceptance: `tests/dungeon.rs`, a walkthrough bot, completes the ruin from
  the entrance to the stairs out in 4,122 ticks without dying. It checks every
  mechanic on the way (keys spent, the switch opening the shutter, the shutters
  shutting, the grapple crossing the pits, +1 heart). Recorded as `m7_dungeon.replay`.
- GBA: all 5 golden replays match, including the full dungeon. Worst frame
  during the dungeon run: about 199 of 228 scanlines (opening the pause menu). The
  boss renders correctly (rebuilt from VRAM).
- Two bugs found by looking at screenshots: a stray panel square inside the
  sword sprite (from M6's icon change) and a boss that was invisible half
  the time (its hurt flicker). Both fixed.

## M8 — Audio (2026-11-17)

**Done**
- Music per area (village/overworld, dungeon, boss), title and game-over handling.
- Sound effects: sword, hit, hurt, defeat, pickup, heal, chest, item fanfare,
  secret (switch), door/shutter, text blip, menu open/move/confirm, fall,
  block, grapple, enemy shots, game over.
- Desktop: macroquad audio with background loading; volume settings (music
  and effects separately, on-screen read-out). Browser and Windows builds
  include audio.
- GBA: agb mixer with converted 8-bit sound effects and streamed-sample music.
- assetc: WAV and Ogg decoding, mixing to mono, resampling, 8-bit conversion,
  `[[sound]]`/`[[music]]`, per-map music, and `[[file]]` copies in compose.

**Verified**
- `cargo xtask check` passes (with a new audio-events unit test). All 5 golden
  replays still match on the GBA (audio doesn't change the simulation).
- Native desktop, Windows (Wine) and browser (headless Chrome) builds start and
  run with audio compiled in. The GBA demo with the mixer running has no frame
  over budget (worst 211 of 228 scanlines), so the mixer runs every frame.

**Deferred / open**
- **Listening test by a human:** sound quality, mix balance and the absence
  of audible stutter can't be judged automatically. GBA music is low-fi
  (10.5 kHz, 8-bit) by design.
- Volume settings aren't saved yet (M10 settings).

## M9 — Save/load (2026-11-17)

**Done**
- Core: versioned, checksummed 256-byte save; `save` / `load` /
  `new_title_with_save` / `take_save_request`; autosave at entrances, SELECT in
  the pause menu; title continue / new game / damaged-save message.
- Desktop: save file in the OS data folder. Browser: localStorage via
  `web/save.js`. GBA: SRAM via agb (feature `save-check`; `continue` demo).

**Verified**
- Core (`tests/save.rs`): save in the dungeon (with the grapple), "quit", reload
  through the title, continue: same entrance, items, keys, health and flags,
  with the unlocked door still open. A damaged save is detected (every byte flip in
  a unit test), reported on the title, and a fresh game starts. SELECT on the title
  starts a new game.
- Desktop, as separate processes: run 1 played the first 1,500 dungeon ticks and
  saved from the menu; run 2 continued from the title into the dungeon entrance with
  the unlocked door open; run 3 with one damaged byte showed "SAVE DATA DAMAGED!".
- Browser: `save.js` round-trips 256 bytes and keeps them across page reloads
  (headless Chrome, persistent profile). The game page loads with it.
- GBA (mGBA, same `.sav` file across boots): boot 1 wrote, boot 2 found the
  dungeon save, a damaged SRAM image was rejected, and the `continue` demo went from
  the title into the dungeon. All 5 golden replays still match.

**Deferred / open**
- One save slot. Volume settings aren't saved (M10 settings).
- Not tried on a real GBA cartridge or flash cart (only mGBA).

## M10 — Polish & release builds (2026-11-17)

**Done**
- Credits screen: from the title (B), and once at the end of the game (leaving
  the ruin with its boss beaten; remembered with flag 255).
- Desktop/browser settings: window scale (auto, 1×–6×), fullscreen (F11 or the
  menu), music/sound volume, key rebinding. An options screen on F2 (drawn in the
  game font; the game pauses while it's open). Stored in `settings.txt` next to the
  save, or in `localStorage` in the browser.
- Gamepads: Linux reads `/dev/input/js*` itself, Windows/macOS use `gilrs`, the
  browser uses the Gamepad API (`web/gamepad.js`). One shared mapping.
- Release artifacts (`cargo xtask dist`): Linux tarball, Windows zip, web zip
  (index.html at the root, ready for itch.io / GitHub Pages), GBA zip; each with a
  player README (`docs/PLAYING.md`) and the credits. CI assembles a macOS
  `islet.app` (universal, ad-hoc signed) zip.
- `cargo xtask smoke`: unpacks every artifact into `target/smoke/` and runs it
  as on a fresh machine (empty home folder, only a desktop session's environment).

**Verified**
- `cargo xtask check` passes (87 tests, including new ones for the settings
  file, key rebinding, the options screen's logic and joystick event decoding).
  The dungeon bot now ends at the credits; all 5 golden replays match on the GBA.
- `cargo xtask smoke`: Linux tarball and Windows zip (Wine) both show the title
  and reproduce the M3 tour replay's state hash from the released binaries; the
  web zip, served locally, renders in headless Chrome; the GBA ROM from the zip
  boots in mGBA to the title.
- A settings file with `scale = 2` opens a 480×320 window. The Windows build with
  `gilrs` starts under Wine. The joystick reader ignores this machine's mouse
  (it shows up as `/dev/input/js0` with 32 buttons and no axes).

**Deferred / open**
- **No real gamepad was available**: the Linux reader is tested with recorded
  event bytes, gilrs and the browser path only by starting without a pad.
- **macOS**: built and packaged only in CI, which hasn't run (no remote yet). The
  CI step also tries to start the app; GitHub's runners may have no display.
- The GBA smoke screenshot shows the title's UI and sprites but not the
  playfield (the release ROM doesn't log its scroll for the snapshot tool).
- No AppImage (optional in the plan).
- Pressing keys in the options screen was tested through its logic (unit tests)
  and screenshots, not by typing into a real window.
