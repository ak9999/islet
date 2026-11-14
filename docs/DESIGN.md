# Design notes

Living document. The authoritative plan is `PLAN.md`; this file records how
things actually work as they get built.

## Architecture (M0)

```
             +---------------------------+
             |  game-core  (no_std)      |  rules, state, Game::tick()
             |  game-data  (no_std)      |  generated rooms/tables (M2+)
             +-------------+-------------+
                           | FrameView / AudioEvents (read-only)
          +----------------+-----------------+
          |                                  |
  platforms/desktop (std, macroquad)   platforms/gba (nightly, agb)
  Linux / Windows / macOS / WASM       Game Boy Advance
```

- Logical screen: 240×160, 16 px HUD strip at the top, 15×9 room of 16 px
  metatiles below it.
- Colours are GBA 15-bit (`game_core::Rgb15`) everywhere.
- Desktop draws into a 240×160 render target, then scales by the largest whole
  number that fits the window, centred with black bars.
- Desktop runs the simulation on a 60 Hz fixed-timestep accumulator (at most 4
  ticks per displayed frame). The GBA ticks once per vblank.

## Controls (desktop)

| GBA button | Keyboard |
|---|---|
| D-pad | Arrow keys / WASD |
| A | Z (or Space) |
| B | X |
| Start | Enter |
| Select | Shift |
| L / R | Q / E |

Desktop extras: F1 toggles the hitbox overlay; Esc quits.

## Movement (M1)

See DECISIONS D-011 for the numbers. The rules:
1. Read the D-pad, cancel opposite directions.
2. Move X, then Y, one pixel step at a time; stop at the first solid pixel.
3. If pushing in only one direction and blocked, look up to 6 px sideways for
   an opening and slide towards it (corner nudge).

## Testing with replays

- `cargo test -p game-core`: unit tests plus golden replays plus random-input
  "never inside a wall" checks.
- `REPLAY_TRACE=1 cargo test -p game-core --test replay -- --nocapture`:
  prints the player position after each line of each replay.
- `ISLET_RECORD=my.replay cargo xtask run`: play, quit, and you have a
  replay file (with its hash) to drop into `crates/game-core/tests/replays/`.
- `cargo xtask gba-replay`: same replay on the GBA, same hash expected.

## Asset workflow (M2)

```
assets/vendor/ (packs, not committed)
   │  cargo xtask assets --compose      (assets/compose.toml says what to cut)
   ▼
assets/src/ (curated PNGs, committed) + assets/manifest.toml (names, flags, animations)
   │  cargo xtask assets                (validates GBA limits, then generates)
   ▼
crates/game-data/src/generated/   tile ids + collision flags, sprite/animation tables
platforms/desktop/assets/atlas.png + src/generated/atlas.rs   texture atlas + rects
platforms/gba/gfx/                GBA-legal PNGs (used from M4)
```

To add a tile:
1. Add a `[[image.cell]]` to `assets/compose.toml` with its source cell and
   layers, or draw it directly into `assets/src/tilesets/overworld.png`.
2. Give it a name (and `solid = true` if it blocks) at the same position in
   the `tiles` list of `assets/manifest.toml`.
3. Run `cargo xtask assets`, which validates it and regenerates everything.
   Use `game_data::tiles::NAME` (or a `TileId` constant) in code.
4. Commit the source image, the manifest and the generated files.
   `cargo xtask check` fails if you forget step 3.

To add an animation, add an entry to the sprite's `anim` list; frames are
sheet frame numbers counted row by row.

## Maps and the Tiled workflow (M3)

Maps live in `assets/maps/*.tmj` (Tiled JSON) and are listed in
`assets/manifest.toml` under `[[map]]`. A map is a grid of rooms; its size must be
a whole number of 15×9-tile rooms (the overworld is 4×4 rooms = 60×36 tiles).
`cargo xtask assets` compiles them into `game_data::maps`.

Tilesets: `assets/maps/tilesets/*.tsj` are **generated** from the manifest, so
don't edit them in Tiled. Every tile carries `name` and `solid` properties, so you
can see in Tiled what each tile is.

Layers (names matter; anything else is an error):

| Layer | Kind | Purpose |
|---|---|---|
| `ground` | tile layer (required) | The metatile in every cell. Every cell must be filled. |
| `detail` | tile layer | A non-empty cell **replaces** the ground tile. Paint decoration without erasing the ground. |
| `collision` | tile layer, `collision` tileset | Red X = force solid, green = force walkable, overriding the tile's own flag. |
| `entities` | object layer | Objects, see below. Use whole-pixel positions (snap to grid). |

Objects (set the object's *Class*/type):

| Type | Shape | Properties | Meaning |
|---|---|---|---|
| `spawn` | 16×16 rect at the tile | name (the object's Name), `facing` = down/up/left/right | Where the player can appear. The manifest's `start` names the new-game spawn. |
| `warp` | rect inside one room | `map`, `spawn` (names) | Touching it (hitbox centre inside) fades out and moves the player to that map's spawn. It only triggers on entry, so arriving on a warp is safe. |

Save maps with Tile Layer Format "CSV" (Tiled's default for JSON). Flipped or
rotated tiles, embedded tilesets and infinite maps are rejected.

Rough drafts: `python3 tools/mapdraft.py assets/maps/drafts/<name>.txt` turns
an ASCII draft into a `.tmj` (format documented in the script). Once a map has
been edited in Tiled, the `.tmj` is the source of truth.

## Rooms and transitions (M3)

- Collision near an edge looks into the neighbouring room's ROM data
  (`world::Area`), so walls line up and you can only walk off an edge where the
  neighbour is open. Map edges are solid.
- When the hitbox leaves the room, the game scrolls to the neighbour, as in
  Link's Awakening. Horizontal scrolls take 64 ticks and vertical ones 32
  (powers of two, so the interpolation is a shift). The player glides to just
  inside the new room.
- Warps fade out over 16 ticks, load the target, then fade in over 16 ticks.
  Input is ignored during scrolls and fades.
