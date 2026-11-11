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

## Tiled workflow

To be written in M3 (layers: ground, detail, collision, entities).
