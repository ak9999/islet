# Milestone 0 report: skeleton and toolchains

**Status: M0 is complete.** The project builds for Linux, the browser, Windows and the Game Boy Advance. Each build shows the same test screen, drawn from the shared `no_std` game core. `cargo xtask check` passes. macOS builds are set up in CI but have not run yet (see "What's left").

## Every target running

| Target | How it was checked | Result |
|---|---|---|
| Linux desktop | `cargo xtask run`; automated screenshot | Test pattern at ×4 (960×640), right way up |
| Browser (WASM) | `cargo xtask web`; headless Chrome screenshot | Same pattern, centred with black bars in a larger window |
| Windows | `cargo xtask windows --run`: cross-compiled, then run under Wine | Same pattern as native; screenshot saved |
| GBA | `cargo xtask gba-run` in mGBA | ROM boots and logs `islet: game-core linked, data format v0`; you confirmed the dark-blue screen |
| no_std rules | `cargo xtask check` | Passes. I added a float, then a `std` import, to `game-core` and confirmed each one breaks the build |
| macOS | CI job written | **Not run yet**: the repo has no GitHub remote |

The test screen (HUD strip, eight colour bars, corner markers) is defined once, in `game-core`, and the frontends only draw it. This is the PLAN's main rule ("frontends only draw what core tells them"), working from day one.

## What was built

- **`crates/game-core`**: the shared game logic, `#![no_std]`, so it runs on the GBA. Its guardrails:
  - floats are a compile error;
  - `unwrap`, `expect` and `panic` are compile errors;
  - `unsafe` is forbidden;
  - a compile-time check keeps `Game` under 24 KB;
  - another compile-time check confirms that HUD plus one room equals 240×160.

  For M0 it holds only the screen constants, a GBA-format colour type (`Rgb15`), the test pattern and a minimal `Game` with `tick()`. It has 5 unit tests.
- **`crates/game-data`**: placeholder for the generated maps and tables (M2).
- **`platforms/desktop`**: one macroquad frontend for Linux, Windows, macOS and web. It draws a 240×160 image, scales it by a whole number with letterboxing, and runs the game at a fixed 60 ticks per second.
- **`platforms/gba`**: built from the official agb template, as a separate workspace on nightly Rust.
- **`tools/assetc`**: stub until M2.
- **`xtask`**: the build commands from PLAN §7: `check`, `assets`, `run`, `web`, `windows`, `gba`, `gba-run`, `dist`. Run `cargo xtask help` for the list.
- **CI** (`.github/workflows/ci.yml`): runs the full check on Linux, plus release builds on Windows and macOS. The macOS build is a universal binary for both Intel and Apple Silicon.
- **Docs**: `docs/PROGRESS.md`, `docs/DECISIONS.md` (9 entries), `docs/DESIGN.md`, `docs/CREDITS.md`, and a `README.md` quick start.

The `.rs` files have comments that explain Rust concepts as they come up (`no_std`, workspaces, lints, `async` main loops), since you're learning Rust.

## Problems hit and how they were solved

1. **The newest nightly can't build agb 0.25.0** (the latest agb release). Recent nightly compilers changed two things that agb depends on. agb has fixed both on its main branch but hasn't released the fixes. The fix was to pin the GBA build to `nightly-2026-09-15`, which works. Upgrade the nightly and agb together when agb 0.26 is released (DECISIONS D-001).
2. **The desktop image was upside down.** In macroquad 0.4, the helper that sets up the drawing camera produces a y-up view, which flipped the off-screen image. My first "fix" flipped the screenshot instead of the camera. That was wrong, and the browser test caught it. The real fix is a y-down camera; native, browser and Windows screenshots all confirm it (D-008).
3. **No sudo.** Everything was installed without root:
   - Windows builds use **zig** as the cross-linker instead of MinGW.
   - **mGBA** and **Wine** come from Flathub as user installs.
   - Desktop audio is switched off until M8. It needs the ALSA dev package to link, and nothing plays sound yet (D-004).

## Changes to your machine and files

**Moved:** your `ninja_adventure_asset_pack/` folder is now at `assets/vendor/ninja_adventure/`, where PLAN §4 puts it. It is unchanged. Git ignores it because it is 110 MB; `assets/vendor/README.md` says where to download it again.

**Installed (all user-level, no root):**
- Rust toolchains and targets:
  - `1.99.1` (pinned stable), with the wasm, Windows and thumbv6m targets;
  - `nightly-2026-09-15`, used by the GBA build.
- Two extra nightlies I installed while testing, now unused: `nightly` and `nightly-2026-11-11`. You can remove them with `rustup toolchain uninstall nightly nightly-2026-11-11`.
- `cargo install`: `agb-gbafix`, `cargo-zigbuild`.
- zig 0.17.1 in `~/.local/opt/`, linked from `~/.local/bin/zig`. The download was checked against its published checksum.
- Flatpaks (`--user`): `io.mgba.mGBA` and `org.winehq.Wine//stable-26.08`.

**Git:** I initialised a repository on branch `main` and made one local M0 commit. Nothing was pushed.

## What's left

- **macOS has never been built.** That needs a Mac or CI, and CI needs a GitHub remote. Creating the remote is your call (PLAN §0 says to ask before anything involving accounts). After you push, the CI workflow builds macOS automatically.
- **CI has never run.** It is written but can't run until the repo has a remote.

## Next: Milestone 1

Fixed-point maths (`Fx`), button input (`Buttons`), `FrameView`, and a player box that moves in 8 directions and slides along the walls of a hard-coded 15×9 room. M1 also adds the first replay test with a golden hash. Desktop gets keyboard controls; the GBA already compiles the same core.

---

# Milestone 1 report: core loop and movement

**Status: built and tested.** One thing only you can check: whether the movement *feels* right. Run `cargo xtask run` and walk around.

- **What you can do:** walk a placeholder character around a test room with arrows/WASD. Walls stop you, you slide along them when moving diagonally, and walking into a corner you only clip by a few pixels slides you around it, as in Link's Awakening. Press F1 to see the collision box.
- **Determinism proven on three platforms:** a scripted 740-tick replay gives the same state hash (0x8fb5c145) in the unit tests, the desktop build and the GBA (in mGBA). This is the payoff of the no-floats, fixed-point design: the ARM GBA computes bit-for-bit what the PC does.
- **Replays as tests:** `ISLET_RECORD=my.replay cargo xtask run` records your play session. Dropping the file into `crates/game-core/tests/replays/` makes it a regression test.
- **Tuning:** the knobs are at the top of `crates/game-core/src/player.rs`: `WALK_SPEED` (1.25 px/frame) and `NUDGE_MAX` (6 px). After changing them, run `UPDATE_GOLDEN=1 cargo test -p game-core --test replay` to accept the new golden hash.
- **Not yet:** the GBA screen still shows only the dark-blue backdrop (rendering the room is M4). Real art arrives in M2.

---

# Milestone 2 report: asset pipeline and real art

**Status: done.** The game now uses real art from the Ninja Adventure pack, converted by a pipeline that refuses anything the GBA couldn't display.

- **Look:** `cargo xtask run`. The room has grass, flowers, bushes, boulders and a tree, and the player is the pack's "Boy" character with walk animations in all four directions.
- **How art gets in:** `assets/compose.toml` records which pieces are cut from the pack. `assets/manifest.toml` names each tile (and says whether it's solid) and lists the animations. `cargo xtask assets` checks everything against the GBA's limits, then generates the code and images every platform uses. `docs/DESIGN.md` has a step-by-step "add a tile" guide.
- **Acceptance checks:**
  - Running the pipeline twice gives byte-identical files.
  - A deliberately broken tile (21 colours in one 8×8 block) is rejected with a message naming the tile and position.
  - CI now also fails if someone changes art without regenerating.
- **Still the same game:** the movement replay produces exactly the same positions as in M1. The GBA still computes the identical result.
- **Not yet:** the GBA screen is still blue (drawing there is M4), and the HUD hearts are placeholders (M6).

---

# Milestone 3 report: rooms, maps and transitions

**Status: done.** There's now a 4×4-room overworld (village with a house, a road, forests, meadows and rocks) and a house you can enter.

- **Play it:** `cargo xtask run`. Walk off any open edge and the screen scrolls to the next room, as in Link's Awakening. Walk into the house door: the screen fades, you're inside, and you can walk out again.
- **Watch the acceptance run:** `ISLET_REPLAY=crates/game-core/tests/replays/m3_tour.replay cargo xtask run`. It visits all 16 rooms and goes in and out of the house. The route comes from an autopilot test that finds its own paths, so it keeps working when maps change.
- **Maps are Tiled files** (`assets/maps/*.tmj`), with the layer and object conventions in `docs/DESIGN.md`. Tiled isn't installed (no new installs), so I drafted the maps as ASCII and converted them with `tools/mapdraft.py`. They'll open in Tiled whenever you install it.
- **GBA:** still a blue screen. Drawing these maps there is the next milestone (M4); the GBA still computes identical movement.

---

# Milestone 4 report: GBA canary

**Status: done.** The GBA version now draws the game: real tiles, the animated hero, scrolling between rooms, and fades into the house.

- **Try it:** `cargo xtask gba-run`, or open `dist/islet.gba` in mGBA. Arrow keys plus mGBA's button mapping control the hero.
- **Same game, bit for bit:** the 72-second acceptance tour (all 16 rooms, into the house and out) ends in exactly the same state on the GBA as on PC.
- **Fast enough:** the busiest frame uses about 100 of the 228 scanlines the GBA has per frame.
- **Checked without looking:** I can't screenshot mGBA here, so `cargo xtask gba-snapshot TICK out.png` reads the GBA's video memory through mGBA's debugger and rebuilds the picture. GBA and desktop images match tile for tile.
- **Not yet:** the GBA has no HUD (hearts); that comes with the UI milestone (M6) for both platforms.

---

# Milestone 5 report: combat

**Status: done.** You can fight now.

- **Controls:** Z (or Space) swings the sword, X holds up the shield (the hero takes a guard pose and keeps facing the same way).
- **Enemies:** blue slimes wander, red beasts charge when you line up with them, and green octopuses spit rocks (block them with the shield or hit them with the sword). They come back when you re-enter a room, as in Link's Awakening. Defeated enemies sometimes drop hearts or gems.
- **Getting hurt:** you're knocked back and blink while briefly invincible. At zero hearts you respawn at your last entrance with full health.
- **Watch the test fight:** `ISLET_REPLAY=crates/game-core/tests/replays/m5_fight.replay cargo xtask run`. That fight was played by a small bot, and the GBA reproduces it exactly.
- **Not yet:** a proper HUD (hearts and gem count) arrives in M6; the GBA has no HUD until then.

---

# Milestone 6 report: UI and story plumbing

**Status: done.** The game now looks and feels like a game:

- **Title screen** (press START/Enter), then a HUD with your B/A items, gem count and hearts.
- **Talking:** walk up to a villager or the signpost and press A (Z). Text types out in a wooden dialogue box; A finishes or turns the page. There are three villagers in the village and one in the house.
- **Menu:** START opens the inventory. Pick an item and press A or B to put it on that button (try swapping sword and shield).
- **Game over:** if your hearts run out, a GAME OVER screen lets you continue from your last entrance.
- The HUD and all text look the same on desktop and GBA, because the core builds the UI as a grid of tiles that both platforms simply draw.

---

# Milestone 7 report: dungeon

**Status: done.** There's a complete dungeon, "the ruin", entered from the top-right corner of the overworld.

- **Inside:** 10 rooms with small keys and locked doors (walk into a locked door to use a key), chests, a crate to push onto a floor switch, pits to fall into, rooms whose doors slam shut until you beat every enemy, a giant frog mini-boss, the **grapple** (put it on a button in the menu, then fire it at a brazier to pull yourself across pits), a cyclops boss, a heart container, and stairs back outside.
- **Proven completable:** a test bot plays it from the entrance to the exit without dying (about 69 seconds), on PC and identically on the GBA. Watch it: `ISLET_REPLAY=crates/game-core/tests/replays/m7_dungeon.replay cargo xtask run`.
- **GBA:** the 64×64 bosses render correctly, and the busiest frame (opening the menu) still fits within a single frame.

---

# Milestone 8 report: audio

**Status: done (please give it a listen).**

- **Music:** a calm village theme outside and in the house, a dungeon theme in the ruin, a fight theme during the boss, and the village theme on the title screen.
- **Sound effects:** sword swings and hits, getting hurt, defeating enemies, picking up hearts and gems, chests and item fanfares, doors and shutters, the floor switch's "secret" jingle, a typewriter blip for dialogue, menu sounds, falling, pushing blocks, the grapple, and game over.
- **Volume (desktop and browser):** `-` / `=` turn the music down/up and `[` / `]` the sound effects; a small bar shows the level.
- **GBA:** the pack has no tracker music, so the music tracks are converted into compact 8-bit samples. Expect a lo-fi, retro sound; effects play through the GBA's mixer.
- **No installs:** Linux audio normally needs a system development package (ALSA). The build instead points to the audio library that's already on your system, inside the project's own build folder.

---

# Milestone 9 report: save/load

**Status: done.** Your progress is kept.

- **Saving:** the game saves automatically every time you go through an entrance (into the house, into the ruin, out again). You can also save from the menu: START, then SELECT ("GAME SAVED").
- **Continuing:** on the title screen, START continues from your last entrance with your items, hearts, gems, keys, opened chests and unlocked doors; SELECT starts a new game. If the save data is damaged, the title says so and starts a fresh game instead of crashing.
- **Where it's stored:** desktop in your user data folder (`~/.local/share/islet/save.bin` on Linux), the browser in its local storage, the GBA in cartridge save memory (mGBA writes a `.sav` file next to the ROM).
- **Checked on every platform:** saving in the dungeon and continuing in a new run was tested on desktop (separate runs), the browser (storage across page reloads) and the GBA (across emulator boots). Damaged data was rejected everywhere.

---

# Milestone 10 report: polish and release builds

**Status: done, with two things only you can check (a real gamepad, and macOS).** This is the last milestone in the plan.

- **Credits:** press B on the title screen, or finish the game (beat the cyclops and walk out of the ruin): the credits roll once.
- **Options (computer and browser): press F2.** Window size (auto or 1×–6×), fullscreen (also F11), music and sound volume, and key rebinding: pick a button's row, press Enter, then press the new key. "Reset keys" restores the defaults. Your choices are saved next to your save (`~/.local/share/islet/settings.txt` on Linux, the browser's storage on the web).
- **Gamepads:** plug in an Xbox-style controller. The d-pad or left stick moves, A is A, B (or X) is B, Start opens the menu, Back saves in the menu. On Linux the game reads the controller directly, so nothing extra is needed; Windows and macOS use the `gilrs` library (it was already in your local Rust cache, nothing was downloaded); the browser uses its built-in gamepad support. I had no controller to test with. Your mouse shows up as a "joystick" on Linux, and the game correctly ignores it.
- **Release builds:** `cargo xtask dist` makes four archives in `dist/`: `islet-linux-x86_64.tar.gz`, `islet-windows-x86_64.zip`, `islet-web.zip` (ready to upload to itch.io or GitHub Pages) and `islet-gba.zip`. Each comes with a short player guide (README.md) and the credits. The GitHub CI builds a macOS `islet.app` zip once the project is pushed.
- **Tested as on a fresh machine:** `cargo xtask smoke` unpacks each archive into a clean folder and runs it with an empty home folder. The Linux and Windows (Wine) builds show the title and replay the island tour with exactly the same result as the tests. The web build loads in a headless browser, and the GBA ROM boots in mGBA.
- **Not tested:** a physical gamepad, and macOS (CI hasn't run because there's no remote repository yet).
