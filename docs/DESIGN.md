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

## Tiled workflow

To be written in M3 (layers: ground, detail, collision, entities).
