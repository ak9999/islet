# islet

A small top-down action-adventure in Rust, built from a shared `no_std` core
that runs on desktop (Linux/Windows/macOS), in the browser (WASM) and on the
Game Boy Advance. See `PLAN.md` for the full plan and `docs/` for progress.

## Quick start

```bash
cargo xtask run          # desktop window
cargo xtask web          # browser build at http://localhost:8080
cargo xtask gba-run      # GBA ROM in mGBA
cargo xtask check        # everything CI checks
cargo xtask help         # all commands
```

One-time setup (no root needed): `rustup` (installs the pinned toolchains
automatically), `cargo install agb-gbafix cargo-zigbuild`, zig on the PATH
(for Windows builds), and mGBA (`flatpak install --user flathub io.mgba.mGBA`).
Asset packs go in `assets/vendor/` (see the README there).

## How to play

| Action | Keyboard | GBA |
|---|---|---|
| Move | Arrow keys / WASD | D-pad |
| Item on A (sword at first); talk, read, open chests | Z or Space | A |
| Item on B (shield at first) | X | B |
| Menu: choose items for A/B | Enter | START |
| Save (in the menu) | Shift | SELECT |
| Music / sound volume | `-` `=` / `[` `]` | |

The ruin (the dungeon) is in the top-right corner of the overworld. The game
saves automatically at every entrance; on the title screen START continues.
Desktop saves go to your user data folder (e.g. `~/.local/share/islet/save.bin`).
