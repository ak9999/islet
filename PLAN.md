# Project Plan: A Link's Awakening–style Action-Adventure in Rust

**Audience:** an AI coding agent working in a Linux dev environment, supervised by a human who is new to Rust.
**Targets:** Linux, Windows, macOS, WebAssembly (browser), Game Boy Advance. Other consoles later (see §11).
**Working title:** `islet` (placeholder — rename freely). Must not use Nintendo names, art, music or text (no "Zelda", "Link", "Hyrule", "rupee", "Triforce", etc.). The game is *inspired by* Link's Awakening, not a copy of it.

---

## 0. How the agent should use this document

1. Work milestone by milestone (§8). Do not start a milestone until the previous one's acceptance criteria pass.
2. At the end of each milestone: run the full check suite (§7.1), commit, and write a short entry in `docs/PROGRESS.md` (what was done, what was deferred, any decisions made).
3. When a decision isn't covered here, choose the simplest option that keeps the **GBA constraints (§3)** intact, record it in `docs/DECISIONS.md`, and keep going.
4. Stop and ask the human only for: renaming the game, choosing between art packs if both are unsuitable, anything involving money/accounts (itch.io, Apple signing), or deleting work.
5. Explain Rust concepts briefly in commit messages or `docs/` notes when introducing something new (the human is learning).

---

## 1. Key answers to the founding questions

- **Is `no_std` required?** Yes, for the GBA. The GBA has no operating system, so there's no Rust standard library there (target `thumbv4t-none-eabi`). But only the code shared with the GBA needs to be `no_std`. The plan: the **game logic crate is `#![no_std]` (with `alloc` used sparingly)**; the desktop/web frontend uses normal `std`.
- **One logic crate + one crate per platform?** Mostly right, with two refinements:
  - Windows, macOS, Linux **and** the web can share **one** frontend crate, because the chosen library (macroquad) supports all four from the same code.
  - Add a **data crate** (generated maps/tables, `no_std`) and a **tools crate** (asset pipeline, `std`) so art and maps are converted once into forms each platform can use.
- **Design for the weakest target first.** The GBA (16.78 MHz ARM, no FPU, 32 KB fast RAM + 256 KB work RAM, tile/sprite hardware) dictates the rules in §3. Desktop and web simply render the same output at a larger scale. That's what makes a shared core realistic.

---

## 2. Technology choices

| Concern | Choice | Why |
|---|---|---|
| Language/toolchain | Rust **stable** for the main workspace; **nightly** only inside `platforms/gba` | GBA crates need nightly + `build-std`; isolate it so everything else stays stable |
| Desktop + web frontend | **macroquad 0.4** | One crate builds for Windows/Linux/macOS and HTML5/WASM; simple immediate-mode API; no ECS to fight |
| GBA frontend | **agb** (latest 0.x; 0.25 at time of writing) | Most complete Rust GBA library: sprites, backgrounds, sound mixer, tracker music, save support, image import macros, mGBA test runner. Start from its official template repo (`agbrs/template`) |
| Game architecture | Plain structs + fixed-capacity arrays in a `no_std` core | Ports to the GBA; deterministic; easy to test. Avoid Bevy (heavy, `std`-oriented, its GBA support is experimental) |
| Math | Fixed-point integers (own small `Fx` newtype, 24.8 format in `i32`) | GBA has no FPU; also gives bit-exact determinism across platforms |
| Maps | **Tiled** map editor (free, runs on Linux), saved as `.tmj` (JSON) | Industry-standard 2D map editor; converted at build time |
| Sprites editing (optional) | Aseprite or LibreSprite | agb can import `.aseprite` files directly |
| Desktop audio | macroquad's audio (`.ogg`/`.wav`) | Built in |
| GBA audio | agb mixer for SFX (8-bit PCM), `agb_tracker` for music (`.xm` tracker files) | GBA can't decode Ogg |
| Gamepad on desktop (optional, later) | `gilrs` | macroquad has keyboard only; skip on wasm |
| CI | GitHub Actions (Linux, Windows, macOS runners) | macOS builds can't easily be made on Linux |

---

## 3. Hard constraints for `game-core` (the GBA rules)

These apply to `crates/game-core` and `crates/game-data`. Enforce them with lints and CI checks.

1. `#![no_std]`. `extern crate alloc;` is allowed but prefer fixed-size arrays. **No** `std`, `HashMap`, `Arc`, threads, file I/O, or system time.
2. **No floating point.** Use `Fx` fixed-point. Add `#![deny(clippy::float_arithmetic)]` to the core crate.
3. **Fixed logical resolution: 240×160 pixels** (GBA native). Layout: 16 px HUD strip + 240×144 playfield = one room of **15×9 metatiles of 16×16 px**. Desktop/web render this at an integer scale (×4 default, with letterboxing).
4. **Fixed timestep:** `Game::tick()` advances exactly one frame (1/60 s). Frontends call it once per display frame (desktop uses an accumulator to keep 60 Hz).
5. **Entity budget:** max 32 active entities per room in a fixed array; max 64 hardware sprites drawn per frame (GBA has 128 OAM slots; leave headroom for HUD/effects). Sprite sizes from the GBA set only (8×8, 16×16, 32×32, 16×32, 32×16, 64×64…).
6. **Graphics data must be GBA-legal:** every 8×8 tile uses ≤15 colours + transparent from one 16-colour palette; ≤16 background palettes and ≤16 sprite palettes in use at once. The asset pipeline (§5) must validate this and fail loudly.
7. **Large data lives in ROM:** maps, tables and text are `&'static` data generated into `game-data`, never loaded into heap.
8. **Memory budget:** `core::mem::size_of::<Game>()` must stay under 24 KB. Add a compile-time assertion.
9. **Avoid division and deep recursion in per-frame code** (GBA has no hardware divide). Prefer shifts and lookup tables.
10. **Deterministic RNG** inside core (e.g. xorshift32 seeded by the frontend). No `rand`/`getrandom` in core.
11. No panics on gameplay paths: use saturating math and bounds-checked lookups that degrade gracefully.

---

## 4. Repository layout

```
islet/
├── Cargo.toml                 # workspace: game-core, game-data, desktop, assetc, xtask
├── rust-toolchain.toml        # pinned stable
├── crates/
│   ├── game-core/             # no_std game logic (§6)
│   └── game-data/             # no_std, GENERATED rooms/tables/text + hand-written ids
├── platforms/
│   ├── desktop/               # macroquad frontend: Linux/Windows/macOS/WASM
│   │   └── web/index.html     # wasm loader page (vendor mq_js_bundle.js locally)
│   └── gba/                   # SEPARATE cargo workspace (nightly, agb), excluded from root
│       ├── rust-toolchain.toml
│       └── .cargo/config.toml
├── tools/
│   └── assetc/                # std asset pipeline (§5)
├── xtask/                     # `cargo xtask <cmd>` build helper (§7)
├── assets/
│   ├── vendor/                # downloaded packs, unmodified, each with its LICENSE
│   ├── src/                   # curated/edited art used by the game
│   ├── maps/                  # Tiled .tmj/.tsj files
│   └── audio/
├── docs/  (PROGRESS.md, DECISIONS.md, DESIGN.md, CREDITS.md)
└── .github/workflows/ci.yml
```

`platforms/gba` is excluded from the root workspace (`exclude = ["platforms/gba"]`) and depends on `game-core` and `game-data` by path.

---

## 5. Assets

### 5.1 Sources (verify each licence file on download; record in `docs/CREDITS.md`)

| Pack | What it has | Licence | Role |
|---|---|---|---|
| **Ninja Adventure** by Pixel-boy & AAA — pixel-boy.itch.io/ninja-adventure-asset-pack | 16×16 top-down tilesets, many characters/monsters/bosses with animations, UI theme, fonts, SFX, music | CC0 | **Primary pack.** Most complete; consistent palette |
| **Zelda-like tilesets and sprites** by ArMM1998 — opengameart.org/content/zelda-like-tilesets-and-sprites | 16×16 overworld, cave and indoor tilesets, hero with sword animation, effects, objects, UI | CC0 | Secondary: extra tiles/objects. Mix only after palette-matching |
| **Kenney** packs (e.g. Tiny Dungeon / Tiny Town) — kenney.nl | Small 16×16 tiles | CC0 | Fallback filler |
| CC0 `.xm` tracker music (OpenGameArt, The Mod Archive filtered to public-domain/CC0) | Music the GBA can play | Check each | GBA music (M9) |

Rules: prefer one consistent art style; credit authors in `docs/CREDITS.md` and the in-game credits even though CC0 doesn't require it; never use ripped Nintendo sprites/music.

Note for the human: the agent may need you to download itch.io packs manually (the download goes through a browser button) and drop the zip into `assets/vendor/`.

### 5.2 Pipeline (`tools/assetc`)

Input: `assets/src/**/*.png`, `assets/maps/*.tmj`, `assets/audio/*`, plus a manifest `assets/manifest.toml` that lists every tileset, sprite sheet (frame size, animations, which palette group) and sound with a stable ID.

Output (all deterministic; committed or regenerated by `cargo xtask assets`):
- `crates/game-data/src/generated/*.rs` — room tile indices, collision flags, entity spawn lists, warp/door tables, animation tables, dialogue strings, IDs as `enum`s/consts. Shared by all platforms.
- `platforms/desktop/assets/` — texture atlas PNG(s) + a generated Rust table mapping tile/sprite IDs to atlas rectangles.
- `platforms/gba/gfx/` — palette-reduced, tile-aligned PNG/aseprite files arranged for agb's `include_background_gfx!` / `include_aseprite!`, in the same ID order as `game-data`; SFX converted to 8-bit mono WAV at the mixer rate.

Validation (fail the build with a clear message): tile size multiple of 8; ≤15 colours per tile per palette; palette count limits (§3.6); every map tile/entity references a known ID; room size exactly 15×9.

---

## 6. `game-core` architecture

Public API (sketch; refine as needed):

```rust
#![no_std]
pub struct Buttons(u16);            // bitflags: A, B, SELECT, START, RIGHT, LEFT, UP, DOWN, R, L (GBA order)

pub struct Game { /* all state, fixed-size */ }

impl Game {
    pub fn new(seed: u32) -> Self;
    pub fn tick(&mut self, input: Buttons);          // one 60 Hz frame
    pub fn frame(&self) -> FrameView<'_>;            // what to draw
    pub fn drain_audio(&mut self) -> AudioEvents;    // SFX/music requests this frame
    pub fn save(&self, out: &mut [u8; SAVE_SIZE]);   // versioned, checksummed
    pub fn load(&mut self, data: &[u8]) -> Result<(), SaveError>;
}

pub struct FrameView<'a> {
    pub bg_layers: [BgLayer<'a>; 2],   // tilemap refs + scroll (room transition = scroll both)
    pub sprites: &'a [SpriteCmd],      // id, frame, x, y, flip_x, priority, palette
    pub hud: HudState,                 // hearts, items, gems, keys
    pub text_box: Option<TextBox<'a>>, // dialogue
    pub fade: u8,                      // 0..=16 screen fade
}
```

Frontends **only** read `FrameView` and `AudioEvents`; they never contain gameplay rules. This is the contract that keeps all platforms identical.

Internal modules: `fx` (fixed-point), `input` (edge detection, buffering), `world` (room loading from `game-data`, room-to-room scroll transitions like Link's Awakening, warps), `collision` (tile flags: solid, water, pit, ledge, stairs; AABB vs tiles and entities), `entity` (player, enemies, projectiles, pickups, NPCs, blocks — enum-based, fixed array), `player` (8-direction movement, 4-direction facing, sword swing arc, shield, item use on A/B, knockback + invincibility frames), `ai` (small state machines per enemy type), `ui` (title, HUD, pause/inventory, dialogue typewriter, game over), `save`, `rng`.

Testing hooks: `Game::state_hash()`; replay tests feed a recorded `[Buttons]` sequence and compare the hash to a golden value.

---

## 7. Build, run and test on Linux

Set up once (Ubuntu/Debian names; adapt for other distros):

```bash
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown x86_64-pc-windows-gnu thumbv6m-none-eabi
# desktop libs for macroquad on Linux
sudo apt install pkg-config libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev
# Windows cross-compile + test
sudo apt install mingw-w64 wine64
# GBA
rustup toolchain install nightly --component rust-src clippy rustfmt
sudo apt install mgba-qt binutils-arm-none-eabi
cargo install agb-gbafix
# Tools
sudo apt install tiled
```

`xtask` commands the agent must implement (`cargo xtask <cmd>`):

| Command | Does |
|---|---|
| `check` | fmt check, clippy (`-D warnings`), all tests, **no_std check** (`cargo build -p game-core -p game-data --target thumbv6m-none-eabi`), wasm build, GBA build |
| `assets` | run `assetc`, regenerate data |
| `run` | run desktop build |
| `web` | build wasm release, copy to `dist/web/` with `index.html` + local `mq_js_bundle.js`, serve with `python3 -m http.server -d dist/web 8080` |
| `windows` | cross-compile `x86_64-pc-windows-gnu`, zip to `dist/`, optionally `wine` smoke run |
| `gba` | build in `platforms/gba`, run `agb-gbafix` → `dist/islet.gba` |
| `gba-run` | open the ROM in mGBA |
| `dist` | all release artifacts that can be built on Linux |

### 7.1 Check suite (must pass at each milestone)
`cargo xtask check` plus: replay tests green; manual play-test notes in `PROGRESS.md`.

### 7.2 Gotchas to remember
- macroquad's wasm build does **not** use `wasm-bindgen`. Keep `getrandom`, `rand`, `wasm-bindgen`-based crates out of the desktop crate's wasm dependency tree, or the page will fail to load.
- Never block in the macroquad main loop (the browser can't pause WASM).
- macOS: build in CI on a macOS runner (both `aarch64-apple-darwin` and `x86_64-apple-darwin`, merge with `lipo`, wrap in `.app`). Unsigned builds show a Gatekeeper warning; signing needs a paid Apple account → ask the human.
- GBA real frame rate is ~59.73 Hz; acceptable to treat as 60.

---

## 8. Milestones

Each milestone ends with: check suite green, commit, `PROGRESS.md` entry.

**M0 — Skeleton & toolchains**
- Workspace per §4; `rust-toolchain.toml`; CI workflow running `xtask check` on Linux and builds on Windows/macOS.
- Desktop: window shows a 240×160 coloured test pattern scaled ×4. Same in the browser.
- GBA: `platforms/gba` created from the agb template, links `game-core`, shows a solid colour in mGBA.
- ✅ Accept: `cargo xtask check` passes; `xtask run`, `xtask web`, `xtask gba-run` all show the test screen; Windows `.exe` runs under Wine.

**M1 — Core loop & movement (placeholder art)**
- `Fx`, `Buttons`, `Game::tick`, `FrameView`. A player box moves 8-directionally at LA-like speed in a hard-coded 15×9 room with solid walls.
- Desktop renders `FrameView` with coloured rectangles. Keyboard: arrows/WASD, Z=A, X=B, Enter=Start, Shift=Select.
- ✅ Accept: movement + wall sliding feel right; replay test with golden hash; size assertion present.

**M2 — Asset pipeline & real art**
- Download/curate packs (§5.1), write `manifest.toml`, implement `assetc` incl. validation.
- Player walk animations in 4 directions, one tileset rendered on desktop from the atlas.
- ✅ Accept: `xtask assets` is deterministic (running twice yields no diff); validation catches a deliberately broken test image.

**M3 — Rooms, maps and transitions**
- Tiled workflow documented in `docs/DESIGN.md` (layers: ground, detail, collision, entities; custom properties for warps/doors).
- Overworld of 4×4 rooms; LA-style scroll transition when walking off-screen edges; door/stairs warps into an interior.
- ✅ Accept: walk across all 16 rooms and into a house and back.

**M4 — GBA canary (do not skip)**
- GBA frontend renders `FrameView`: room tilemap via agb backgrounds, sprites via objects, transitions via scroll registers, input mapping.
- ✅ Accept: the M3 slice plays in mGBA at full speed with no visual corruption; any constraint violations found are fixed in core/pipeline, not hacked around in the frontend.

**M5 — Combat**
- Sword swing (hitbox arc), shield block, health in hearts, knockback, invincibility frames, death/respawn.
- Three enemy types with distinct AI (wanderer, charger, projectile shooter); drops (hearts, gems).
- ✅ Accept: enemies can be fought on all platforms incl. GBA; replay test for a scripted fight.

**M6 — UI & story plumbing**
- HUD, dialogue box with typewriter text and NPC interaction (A to talk), signposts, title screen, pause/inventory with A/B item assignment, game over, fade transitions, 8×8 bitmap font from the packs.
- ✅ Accept: talk to 3 NPCs; assign items; pause works everywhere.

**M7 — Dungeon mechanics**
- One dungeon of ~12 rooms: small keys + locked doors, chests, push blocks, floor switches, pits (fall → respawn with damage), dark/one-way doors, a mini-boss, a boss, a dungeon item (e.g. a hookshot-like grapple or a bracelet to lift pots), heart container.
- ✅ Accept: the dungeon is completable start to finish on desktop and GBA.

**M8 — Audio**
- Desktop: music per area, SFX for sword, hit, pickup, door, text blip, menu.
- GBA: SFX through agb mixer; music via `agb_tracker` using CC0 `.xm` files (or silence if none suitable yet — record in DECISIONS).
- ✅ Accept: no audio stutter; volume settings on desktop.

**M9 — Save/load**
- Versioned, checksummed save blob from core. Desktop: file in the OS data dir. Web: browser localStorage (via a small JS shim or a crate compatible with macroquad wasm). GBA: cartridge SRAM via agb's save API.
- ✅ Accept: save in the dungeon, quit, reload, continue on each platform; corrupted save is detected and handled.

**M10 — Polish & release builds**
- Settings (scale, fullscreen, key rebinding), gamepad via `gilrs` on native desktop, credits screen.
- Artifacts: Linux tarball (optionally AppImage), Windows zip, macOS `.app` zip from CI, web bundle ready for itch.io/GitHub Pages, `.gba` ROM.
- ✅ Accept: fresh-machine test of each artifact (Wine for Windows; CI runner for macOS).

**M11+ — Content**
- Expand overworld, more dungeons, more enemies/items, a short story. Track progress against GBA ROM/RAM budgets each milestone.

---

## 9. Definition of done for the vertical slice
Title screen → small overworld with a village and NPCs → one complete dungeon with boss → save/load → credits, playable identically on Linux, Windows, macOS, browser and GBA (emulator).

## 10. Risks & mitigations
| Risk | Mitigation |
|---|---|
| Art packs violate GBA palette limits | Pipeline validation from M2; pick the pack with the tightest palette (Ninja Adventure); palette-reduce in `assetc` |
| Core accidentally uses `std`/floats | no_std target build + clippy lint in CI from M0 |
| GBA performance | Canary at M4; profile in mGBA; cap entities; avoid division |
| agb/macroquad breaking changes | Pin exact versions in `Cargo.lock`; upgrade deliberately |
| Mixed art styles look off | One primary pack; secondary only after recolouring to the primary palette |
| Legal | Original names/story; no Nintendo assets; credits file maintained |

## 11. Other consoles (later)
- **GBA** is covered above (homebrew-friendly; runs on emulators, flash carts, and real hardware).
- **Nintendo DS / 3DS** have Rust homebrew communities (e.g. `ctru-rs` for 3DS) — feasible later with a new frontend crate over the same core.
- **Switch, PlayStation, Xbox**: require joining each platform's developer program and using NDA SDKs; that code can't be public. The `game-core` + `FrameView` design makes a port realistic once access exists; nothing to do now.
