# Decisions

Choices not spelled out in PLAN.md, newest last. Each entry: what, why, and
when to revisit.

## D-001 — Pinned toolchains (M0)

- Root workspace: Rust **1.99.1** (`rust-toolchain.toml`).
- GBA: **nightly-2026-09-15** (`platforms/gba/rust-toolchain.toml`).

**Why the GBA nightly is two months old:** agb 0.25.0 (latest release,
2026-07-22) does not compile on current nightlies. Its `agb_hashmap` uses
`const Vec::new_in`, which nightly put behind `#![feature(allocator_ext)]`
around late September 2026, and an `Allocator` → `AllocatorNightly` rename
followed in early November. Both are fixed on agb's main branch but not
released. **Revisit:** when agb 0.26 ships, bump agb and the nightly together.

## D-002 — Asset pack location

The pack provided at `./ninja_adventure_asset_pack` was moved to
`assets/vendor/ninja_adventure/` (layout of PLAN.md §4). Vendor packs are
git-ignored (110 MB); `assets/vendor/README.md` says how to re-download them.
Converted output (M2) is committed, so CI does not need the packs.

## D-003 — Test pattern defined in core

The M0 test screen is a list of rectangles in `game_core::test_pattern`, drawn
by the frontends, so M0 already proves "frontends only draw what core says".
Colours use the GBA's 15-bit format (`game_core::Rgb15`) everywhere, so desktop
can only show colours the GBA can show.

## D-004 — macroquad audio feature off until M8 (superseded by D-030)

macroquad is used with `default-features = false`. Its audio backend needs the
ALSA development package (`libasound.so`) to link on Linux, which isn't
installed here, and nothing plays sound before M8. **Revisit in M8:** enable the
`audio` feature, and install `alsa-lib-devel` (Fedora) / `libasound2-dev`
(Debian) locally; CI already installs it.

## D-005 — Windows cross-compiling with zig instead of MinGW (superseded by D-036)

`cargo xtask windows` uses the system MinGW linker (`x86_64-w64-mingw32-gcc`)
when present, otherwise `cargo-zigbuild` (zig as the linker). zig installs
without root (`python3 -m pip install --user ziglang`;
`cargo install cargo-zigbuild`). Same target (`x86_64-pc-windows-gnu`).

## D-006 — Screenshot hook for automated smoke tests

Setting `ISLET_SCREENSHOT=path.png` makes the desktop build render 10 frames,
save the window to a PNG and exit. Used to check rendering without a human
(and to smoke-test the Windows `.exe` under Wine). Native only.

## D-007 — Formatting

`rustfmt.toml` uses `max_width = 100` and `use_small_heuristics = "Max"`
(fewer, longer lines). It applies to the GBA crate too.

## D-008 — y-down camera for the render target (desktop)

macroquad 0.4's `Camera2D::from_display_rect` is y-up (negative y zoom), which
drew the 240×160 render target upside down. The first fix attempt "corrected"
the screenshot instead of the camera, and the browser test caught it. The
desktop frontend now builds its camera with a positive y zoom
(`logical_camera` in `platforms/desktop/src/main.rs`). Verified with
screenshots on native and in headless Chrome.

## D-009 — mGBA and Wine from Flathub (user installs)

Fedora has no mGBA package. `flatpak install --user flathub io.mgba.mGBA`
installs it without root. `cargo xtask gba-run` looks for `$MGBA`, then
`mgba-qt`/`mgba` on the PATH, then this Flatpak. mGBA 0.10.5 has no
command-line scripting, so automated checks of the ROM use its debug log
(`agb::println!` → `-C logToStdout=1`).

Wine is installed the same way
(`flatpak install --user flathub org.winehq.Wine//stable-26.08`).
`cargo xtask windows --run` uses a system `wine` if present, otherwise this
Flatpak. It passes the screenshot path as a `Z:\...` Windows path.

## D-010 — `FrameView` shape for M1

`bg_layers` is `[Option<BgLayer>; 2]`. One room is visible normally; two
during the M3 scroll transition. Each layer gives the room's screen position, so
frontends never deal with the HUD offset. Sprite positions are also screen
pixels. `text_box` is left out until M6 (dialogue). Player sprite frames are
`facing * 4 + walk_frame` (facing order: down, up, left, right), matching the
column/row layout of character sheets in the art pack. M2 may refine this.

## D-011 — Movement model and tuning

All in `crates/game-core/src/player.rs`:
- Walk speed 1.25 px/tick (75 px/s ≈ 4.7 tiles/s). Diagonal speed per axis
  is ×181/256 (≈0.707), so diagonals aren't faster.
- The hitbox is 12×10 px at the bottom of the 16×16 sprite (the feet). The head
  may overlap walls above, which gives the usual top-down depth look.
- Movement goes one axis at a time, one whole pixel at a time. Being blocked on
  one axis doesn't stop the other, which is what gives wall sliding.
- **Corner nudge:** when pushing straight (single direction) into a corner
  that the hitbox overlaps by ≤ `NUDGE_MAX` = 6 px, the player slides
  sideways towards the opening. On a tie, left/up wins (deterministic).
- **Facing:** the current facing is kept while still held; otherwise a newly
  pressed direction (vertical before horizontal); otherwise any held one.
- Opposite directions held together (keyboard) cancel out.

These are first guesses; tune them by feel.

## D-012 — Replay files and golden hashes

Text format, one `<ticks> <BUTTONS>` run per line, e.g. `30 UP+RIGHT`; `-`
means nothing is held. The expected hash goes in a `#! hash 0x…` comment line.
Every `crates/game-core/tests/replays/*.replay` is a test (seed 0). The
desktop build can record (`ISLET_RECORD=f.replay`) and play
(`ISLET_REPLAY=f.replay`) these, so a bug found while playing can become a
regression test by copying the file into that folder. After an
*intentional* gameplay change:
`UPDATE_GOLDEN=1 cargo test -p game-core --test replay`, then review the diff.

## D-013 — Cross-platform determinism check on the GBA

The GBA crate has a `replay-check` feature that plays the golden replay at
boot and logs the hash. `cargo xtask gba-replay` builds it, runs mGBA and
compares the hash with the replay file's. It isn't part of `xtask check`,
because CI has no emulator. M1 result: same hash (0x8fb5c145) on x86 tests,
x86 desktop and the ARM7 GBA.

## D-014 — Two asset steps: compose (vendor → `assets/src`) and build

`assets/compose.toml` records exactly which 16×16 cells are cut from which
pack sheet, and how they are layered (e.g. a bush drawn over grass).
`assetc compose` writes the curated images to `assets/src/`, which is
committed. `assetc build` reads only `assets/src` and the manifest, so CI and
fresh clones work without the 110 MB vendor packs. Hand-edited art can also go
straight into `assets/src/`; just leave it out of compose.toml so a re-compose
doesn't overwrite it.

## D-015 — Generated files are committed and checked

`assetc build` writes `crates/game-data/src/generated/*`,
`platforms/desktop/{assets/atlas.png, src/generated/atlas.rs}` and
`platforms/gba/gfx/*`. Generation is a pure function (sorted maps, fixed PNG
settings), so output is byte-identical every run. `cargo xtask check` runs
`assetc check`, which fails if any committed generated file is stale.
Generated Rust is marked `#[rustfmt::skip]` and `#[allow(missing_docs)]`.

## D-016 — Tile ids, unused cells, and outside the room

A metatile id is its cell index in the tileset image (row by row), then the
next tileset continues numbering. Tiled (M3) uses the same order. Unused
cells (`_`) still take an id but are flagged solid, so a stray reference can't
open a hole in a wall. Outside the room, `TileId::OUTSIDE` (255) is not in the
table, and unknown ids are treated as solid. Adding tiles: append them, because
reordering changes ids.

## D-017 — Every colour snapped to the GBA's 15-bit palette

The pipeline converts every pixel to RGB555 and back (`x<<3 | x>>2`) before
writing the desktop atlas and the GBA images. Desktop and browser therefore
show exactly the colours the GBA will. Validation rejects semi-transparent
pixels and more than 15 colours in any 8×8 block. Background colour sets are
packed into at most 16 palettes (currently 2), and each sprite palette group
must fit in 15 colours (currently 1 group).

## D-018 — GBA graphics format: PNGs for now, decided in M4

`platforms/gba/gfx/` currently holds GBA-legal PNGs: `bg_tiles.png` (metatiles
in id order, 16 per row) and `sprites/*.png`. M4 decides between feeding these
to agb's import macros and having assetc emit raw 4bpp tile and palette data.
The validation rules above apply either way.

## D-019 — Animation model

Animations (`game_data::sprites::ANIMS`) are frame lists with a fixed number of
ticks per frame, and are stepped by counting (no division). The player has
idle and walk animations for each of the four facings. Walking starts on step 1, so a
foot is already forward and movement feels immediate. Turning while walking keeps
the step, so the feet don't reset. The player character is the pack's "Boy"
sheet (4 columns = down/up/left/right; rows 0-3 = walk cycle).

## D-020 — Map format choices (M3)

- One `.tmj` per map, covering all of its rooms (easier to edit than one file per
  room); assetc splits it into 15×9 rooms.
- The `detail` layer *replaces* the ground tile instead of drawing over it. Tiles
  are pre-composited metatiles, so real layering would mean generating new
  combined tiles at build time; not needed yet.
- Collision per cell = the tile's `solid` flag, unless the `collision` layer
  overrides it. Flags are baked into each room at build time
  (`RoomData.flags`), so the core never looks up the tile table for maps.
- Objects use a generic `Thing { kind, a, b }` slot in addition to spawns and
  warps, so later milestones add kinds without changing the data layout.
- Tiled isn't installed here (the human asked for no new installs). Maps are
  drafted as ASCII and converted by `tools/mapdraft.py` (Python standard
  library only), and the `.tsj`/`.tmj` files follow Tiled 1.10+'s JSON format
  so they open in Tiled later. `serde_json` was added to assetc to read them.

## D-021 — Room transitions (M3)

The scroll speed is chosen so tick counts are powers of two: 240 px in 64 ticks,
144 px in 32. The previous room is kept as a RAM copy during the scroll so any
changes to it (M7) still show while it slides away. Warps fire only when the
hitbox centre *enters* the rectangle, so a spawn placed next to or on a warp
can't bounce the player back.

## D-022 — Autopilot acceptance test (M3)

`crates/game-core/tests/tour.rs` plays the M3 acceptance route ("all 16 rooms,
into the house and back") with a path-finding autopilot instead of a hand
written route, so map edits don't break it as long as everything stays
reachable. `RECORD_TOUR=1` saves its inputs as `m3_tour.replay`, a golden
replay you can also watch on desktop.

## D-023 — GBA graphics as raw data from assetc (M4; resolves D-018)

assetc emits GBA 4bpp tile data (`platforms/gba/gfx/*.4bpp`) and
`platforms/gba/src/generated/gfx.rs` (palettes, an agb `TileSet`, `Sprite`
statics), built from its own validated palette packing. agb's import macros
aren't used: they run their own palette optimiser, and sprites would need one
PNG per frame or Aseprite files. The generated file has the GBA crate's only
`unsafe` (agb's `TileSet::new`/`Sprite::new` require aligned data, which the
`#[repr(align(4))]` wrapper guarantees).

## D-024 — GBA renderer design (M4)

- Rooms go into one 64×64-tile background (32×32 metatiles, wrapping). Each
  room sits at its own position in the map (`BgLayer.map_x/map_y` from core),
  so a scroll only writes the incoming room once and never rewrites the old one.
- A per-cell cache skips unchanged metatiles. Cells on screen are written
  immediately; off-screen ones at most 16 per frame (agb's `set_tile` costs
  about 0.6 scanlines). Worst frame over the whole M3 tour: about 100 of 228
  scanlines, except the very first frame of the game (165, drawn before
  anything is visible).
- Window 0 limits the playfield and sprites to y ≥ 16 (the HUD strip). Fades use
  the blend unit's darken effect.
- The GBA doesn't draw a HUD yet (desktop shows placeholder hearts); the HUD
  for both platforms is M6.

## D-025 — Verifying GBA output without a screen grab (M4)

`tools/gba_snapshot.py` (Python standard library only) runs mGBA with its
GDB server, pauses it, reads VRAM, palettes, OAM and display registers, and
rebuilds the screen as a PNG. Combined with the `replay-input` feature (the
M3 tour drives the game, `ISLET_FREEZE_TICK` stops it at a tick), `cargo xtask
gba-snapshot TICK out.png` gives an exact GBA picture to compare with desktop's
`ISLET_SCREENSHOT_TICK`. Gotcha: Flatpak's `--filesystem=host` doesn't include
`/tmp`, and if mGBA can't open the ROM its GDB server accepts connections but
never answers. The tool grants the ROM's folder explicitly.

## D-026 — Combat model (M5)

- Entities: a fixed array of 32 `Copy` structs with a `Kind` enum (slime,
  beast, octopus, rock, heart, gem, puff). Update copies a slot out, changes
  it and writes it back, which keeps Rust's borrow rules simple. Enemies spawn
  from the room's map objects every time the room is entered (as in Link's
  Awakening) and vanish during scrolls.
- Sword: 14-tick swing in two phases (side for 5 ticks, then front), a 90°
  arc with generous hitboxes; no movement mid-swing; 1 damage per hit; enemies
  are knocked back and can't be hit again for 20 ticks.
- Shield: hold B. Facing is locked, and contact or rocks from the front are
  blocked (enemies bounce off). There's no shield sprite in the art pack, so the
  player shows the attack pose while guarding.
- Player damage: half-hearts (slime/octopus/rock 1, beast 2), 48 invincibility
  ticks (blinking), 10 ticks of knockback. At 0 health the player spins
  for 90 ticks, then respawns at the last spawn used (game start or the last
  warp) with full health. A game-over screen comes with M6's UI.
- Drops: defeated enemies leave a puff, then a heart (25%), a gem (50%) or
  nothing, chosen by the seeded RNG. Pickups vanish after 8 s.
- Sprites are sorted by their bottom edge so lower things are drawn in front.
  The GBA shows them in reverse order (lower OAM slots draw on top).
- `#! peaceful` / `Game::set_peaceful`: no enemies, used by the M3 tour test
  so exploring tests don't depend on surviving fights.

## D-027 — UI as an 8×8 tile grid (M6)

All UI (HUD, dialogue, menus, title, game over) is one 30×20 grid of 8×8 UI
tile ids that the core rebuilds every tick (`ui.rs`, `modes.rs`), carried in
`FrameView.ui`. Desktop draws the tiles from the atlas; the GBA puts them on a
second background (priority 0) with a per-cell cache. This mirrors the GBA's
text layer, so both platforms show identical UI and text needs no
per-platform code. The UI tiles are background tiles on the GBA, so they share
the 16 palettes with the world (6 used).
- Font: the pack's 8×8 font, recoloured cream and drawn onto the box fill
  (new compose options: 8-px cells and `tint`). Text always sits on a panel,
  as in Link's Awakening. Icons are drawn onto the fill too.
- Dialogue text is word-wrapped at build time (26 columns, 3 lines per page;
  a blank line starts a page), so the core never measures text. It's typed at
  1 character per 2 ticks; A/B shows the whole page, then goes to the next.
- Fades darken the world only, never the UI.
- Opening the pause menu writes about 290 UI cells in one frame on the GBA (may
  drop one frame); every other UI change is small.

## D-028 — Items on buttons; title, pause and game over (M6)

- `Inventory` holds owned items and what's on A and B (start: sword on A,
  shield on B). The pause menu (START) assigns the selected item to A or B,
  swapping with the other button. The player's actions follow the assignment.
- Talking: pressing A with an NPC or sign within 16 px in front opens its
  text instead of using the A item. NPCs turn to face the player and block
  their tile.
- `Game::new_title` starts on the title screen (real frontends);
  `Game::new` starts in play (tests and replays). On the GBA, how long the
  title was shown is mixed into the RNG seed (its only entropy source).
- Death now leads to a GAME OVER screen; START continues from the last spawn.

## D-029 — Dungeon design and mechanics (M7)

- **The ruin**: 4×3 rooms, 10 in use, entered from the overworld's top-right
  room. Route: west room (key 1) → unlock north → hub (block onto switch
  opens the east shutter) → east fight room (key 2; doors shut behind you) →
  pit room → entrance → hub → mini-boss frog (doors shut) → grapple chest →
  hub (grapple to the brazier over the pits) → north room (key 2 opens the
  boss door) → cyclops boss → heart container → stairs out. The hub has a
  second brazier at the bottom so you can never get stuck above the pits.
- **Persistence flags**: 256 bits in `Game`, numbered by assetc
  (`maps::FLAG_COUNT`): chests, locked doors, bosses (+1 for their heart
  container). Rooms reapply them when loaded. Collision across a room edge
  treats an unlocked door in the neighbour as open.
- **Tile flags**: solid, pit and hook (bits 0–2), set per tile in the manifest.
  Entities treat pits as walls; the player falls in (32 ticks), loses half a
  heart and reappears where they entered the room (or last landed with the
  grapple).
- **Shutters**: `switch` (open while a block is on the room's switch; the map
  shows them closed), `clear` (closed while enemies live; the map shows them
  open, so you can walk in and they shut behind you), `oneway`. A shutter
  never closes on the player.
- **Locked doors** open after 12 ticks of pushing with a key; without a key,
  a hint appears after 40 ticks. **Blocks** slide one tile after 16 ticks of
  pushing if the next cell is free; they reset when you leave the room.
- **Grapple** (the dungeon item, on A or B): the hook flies up to 96 px; a
  brazier pulls the player across (pits ignored mid-flight); walls send it
  back; enemies take a hit.
- **Bosses** use 64×64 sprites (GBA's largest). The frog jumps (it can't be
  hit mid-air). The cyclops walks at you and throws rocks in 4 directions; it
  has 10 HP and gets pushed back less.
- An enemy's hurt flicker is now short (first 12 of 20 ticks, every 2): with
  the old one, a boss under attack was invisible half the time.
- Item messages come from `[messages]` in the manifest (`MSG_*`). The item
  is held above the player's head while its message shows.

## D-030 — Audio (M8)

- **Core**: game events set bits in a 32-bit sound mask; `Game::drain_audio()`
  returns it plus the music that should be playing: the map's track
  (manifest `[[map]] music`), the boss theme while the cyclops lives, the
  village theme on the title, silence on game over. Audio is output only and
  isn't in the state hash.
- **Assets**: `compose.toml` `[[file]]` copies the chosen pack sounds and
  music into `assets/src/audio/` (committed, ~6.6 MB). The manifest lists
  `[[sound]]` (≤32) and `[[music]]`.
- **Desktop**: macroquad audio, files embedded with `include_bytes!` (works
  in the browser too; the wasm grows to ~7.6 MB). Decoding happens in background
  coroutines: in a browser it's asynchronous and may never finish without an audio
  device, and blocking startup on it gave a black page. Volume: `-`/`=` for music
  and `[`/`]` for effects, in quarter steps, with a short on-screen read-out. Muted in
  automation (`ISLET_SCREENSHOT`, `ISLET_MUTE`).
- **Linking without installs**: macroquad's Linux audio links `-lasound`, which
  needs the ALSA *dev* package. `platforms/desktop/build.rs` instead symlinks
  `libasound.so` to the system's `libasound.so.2` inside `target/` (no system
  changes; skipped if the dev package exists, as on CI). For the browser,
  `.cargo/config.toml` passes `--allow-undefined` to the wasm linker because
  quad-snd's JS functions are plain externs supplied by `mq_js_bundle.js`.
- **GBA**: agb's software mixer at 10,512 Hz (cheapest). The pack has no
  tracker (`.xm`) files, so instead of silence assetc decodes the Ogg music
  (via `lewton`), mixes it to mono, resamples to 10,512 Hz and stores it as signed 8-bit
  looping samples (capped at 60 s each). Effects are converted the same way.
  Total ROM is about 2.0 MB. Music plays at half volume to leave headroom for
  effects. Worst frame including mixing: 211 of 228 scanlines (opening the
  pause menu in the dungeon), so the mixer is fed every frame (no stutter).
- mGBA is started with `-C mute=1` by the automated GBA checks.

## D-031 — Save/load (M9)

- **Format** (core, `save.rs`): 256 bytes: `ISLT` magic, version, payload
  length, payload, and an FNV-1a checksum. The payload holds the respawn map and
  spawn, health, max health, gems, keys, items with their A/B assignment, all
  256 flags, and the RNG state. Loading rejects short data, wrong magic or version,
  checksum mismatches (a unit test flips every byte) and impossible values.
- **Continue** starts at the last entrance (a warp or the game start), as in
  Link's Awakening; in the dungeon that's its entrance. Opened chests, unlocked
  doors, beaten bosses, keys and items persist.
- **When**: autosave after every warp/entrance, and SELECT in the pause menu
  ("GAME SAVED"). The core only raises a request (`take_save_request`); the
  frontend calls `save` and stores the bytes.
- **Title**: with a valid save, START continues and SELECT starts a new game. A
  damaged save shows "SAVE DATA DAMAGED!" and START begins a new game.
- **Desktop**: `save.bin` in the OS data folder (XDG / `%APPDATA%` /
  Application Support), written via a temporary file and rename. `ISLET_SAVE`
  overrides the location; automated runs (replays, screenshots) never touch the
  real save. **Browser**: `web/save.js` (a miniquad plugin) keeps the blob as
  hex in `localStorage`. Its two functions are imported by
  `platforms/desktop/src/storage.rs`. **GBA**: battery-backed SRAM via agb's save
  slot manager (its own crash safety; a slot it finds corrupted is passed on as
  damaged data, so the title reports it).
- The workspace lint is now `unsafe_code = "deny"` (was `forbid`) so the one
  browser storage module can `allow` its JavaScript calls. `game-core` and
  `game-data` declare `#![forbid(unsafe_code)]` themselves.
- macroquad's JS bundle logs `register_plugin is not defined` at load (in its
  own networking plugin). It's harmless, and the vendored bundle stays unmodified.

## D-032 — Gamepads (M10)

- PLAN.md says `gilrs` on native desktop. On Linux, gilrs needs `libudev`
  through pkg-config at build time (a system development package, which this
  project avoids, see D-030). So Linux gets a small reader for the kernel's
  joystick devices (`/dev/input/js0..7`, opened non-blocking, rescanned every
  half second for hot-plugging); gilrs (WGI backend on Windows) is a dependency
  only for Windows and macOS. The browser reads the standard Gamepad API through
  `web/gamepad.js`.
- Every backend reports the W3C "standard gamepad" layout; one table maps it to
  game buttons: A → A, B or X → B, Start → START, Back → SELECT, LB/RB → L/R,
  d-pad or left stick (half-way push) → d-pad. The Linux reader assumes the
  `xpad` button order most pads use.
- Joystick devices without axes are ignored: some mice register as joysticks
  (this machine's mouse is `/dev/input/js0` with 32 buttons).
- gilrs was already in the local crate cache, so adding it downloaded nothing.

## D-033 — Desktop settings (M10)

- `settings.txt` (`name = value` lines, editable by hand) next to `save.bin`;
  in the browser a second `localStorage` key, through the same storage functions
  with a slot number. Invalid lines fall back to defaults.
- Each button has two keys: the one you rebind and a fixed alternative (the
  arrow keys for the d-pad, Space for A, Right Shift for SELECT…). Binding a
  key removes it from other buttons. Esc, F1, F2, F11 and the volume keys can't
  be bound.
- Window scale "auto" keeps the M1 behaviour (largest whole multiple that
  fits). A fixed scale resizes the window and is capped by what fits.
- Options open with F2 (the GBA has no equivalent, so it's desktop-only and
  doesn't touch the core). The game doesn't tick while they're open.
- Automated runs (replays, screenshots) use the defaults and never write
  settings, so a player's settings can't change test results, unless
  `ISLET_SAVE` points them at a test folder.

## D-034 — Credits (M10)

- Shown from the title screen (B) and once when the player walks out of the
  ruin after beating its boss (flag 255 remembers it, so it's saved too). The
  credits scroll up one line every 16 ticks; when they've scrolled past (or on
  A/START after the first half second) they return to the title (when opened
  from the title) or fade back into the game (after the ending).
- The M7 dungeon replay was re-recorded to include the credits; its new hash
  matches on the GBA.

## D-035 — Release artifacts and smoke tests (M10)

- `cargo xtask dist`: `islet-linux-x86_64.tar.gz`, `islet-windows-x86_64.zip`,
  `islet-web.zip` (files at the zip's root, which itch.io requires),
  `islet-gba.zip`. Each contains the player README (`docs/PLAYING.md`) and
  `CREDITS.md`. (A macOS `.app` build was dropped, see D-037.)
- CI builds call `cargo xtask dist <target>`, so CI and local archives come
  from the same code instead of a second copy of the packaging in workflow
  scripts. Which targets CI builds: see D-038.
- `cargo xtask smoke` is the "fresh machine" test: each archive is unpacked into
  `target/smoke/`, run with an empty `HOME` and only the environment variables a
  desktop session has, and its screenshot must contain a real picture
  (`tools/png_check.py`, standard-library PNG decoder). The Linux and Windows
  builds also replay the M3 tour and must print its golden state hash.
- The Linux binary needs only glibc ≥ 2.34 and libasound at load time (X11 and
  OpenGL are loaded at run time), so no AppImage was made.

## D-036 — Windows builds link with MinGW only (zig removed)

MinGW (`mingw64-gcc`) is now installed locally, so `cargo xtask windows` uses
only `x86_64-w64-mingw32-gcc`, the default linker of the
`x86_64-pc-windows-gnu` target, and the zig / `cargo-zigbuild` fallback from
D-005 is gone. rustup ships Rust's standard library for the target but no
linker or Windows import libraries, which is why a MinGW toolchain is needed.
Local builds and CI (`build.yml` installs `gcc-mingw-w64-x86-64`) now link the
same way. The MinGW-linked `.exe` was checked under Wine (title screen).

## D-037 — macOS dropped as a target

PLAN.md lists macOS, but it can't be built or tested reliably here: linking
needs Apple's linker and the macOS SDK, which only run (and are only licensed)
on Apple hardware, so the build could only ever happen on a CI macOS runner,
and nobody could check the result. The game is small, and the browser build
already runs on a Mac, so macOS was removed (human's decision):

- No macOS archive: the `macos` CI job, `cargo xtask dist macos` and
  `platforms/desktop/macos/Info.plist` are gone.
- The macOS-only code paths are gone too: `gilrs` is now a dependency for
  Windows only, and the save folder no longer has a macOS case. Building from
  source on a Mac would still compile (generic save folder, no gamepads), but
  that isn't supported or tested.
- Targets now: Linux, Windows, browser, GBA.

## D-038 — CI builds only the GBA ROM and the GitHub Pages site

The game is small, so CI doesn't build native apps (human's decision).
`.github/workflows/build.yml`, on every push to `main`:

- **GBA:** `cargo xtask dist gba`; `islet-gba.zip` is kept as a workflow
  artifact (downloadable from the run's page).
- **Web:** `cargo xtask dist web`, and `dist/web/` is deployed to GitHub Pages
  (`actions/upload-pages-artifact` + `actions/deploy-pages`). Needs the
  repository's Pages source set to "GitHub Actions" once. Pages serves the
  game from `/<repo>/`, which works because `index.html` uses relative paths.
  All of a user's project sites share the `<user>.github.io` origin and so
  its localStorage; the `islet_` key prefix (`web/save.js`) keeps the save
  separate from other games there.
- Linux and Windows archives are still made locally with `cargo xtask dist`
  (Windows linked with MinGW, D-036) and checked with `cargo xtask smoke`.
- `ci.yml` (the full `cargo xtask check`) is unchanged. No release job: a
  GitHub release can be added later if wanted.
