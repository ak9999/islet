# islet

A small top-down action-adventure in Rust, built from a shared `no_std` core
that runs on desktop (Linux/Windows), in the browser (WASM) and on the
Game Boy Advance. See `PLAN.md` for the full plan and `docs/` for progress.

## Quick start

```bash
cargo xtask run          # desktop window
cargo xtask web          # browser build at http://localhost:8080
cargo xtask gba-run      # GBA ROM in mGBA
cargo xtask check        # everything CI checks
cargo xtask help         # all commands
```

One-time setup: `rustup` (installs the pinned toolchains automatically),
`cargo install agb-gbafix`, MinGW for Windows builds (`sudo dnf install
mingw64-gcc`, or `gcc-mingw-w64-x86-64` on Debian/Ubuntu), and mGBA
(`flatpak install --user flathub io.mgba.mGBA`).
Asset packs go in `assets/vendor/` (see the README there).

## How to play

| Action | Keyboard | Gamepad | GBA |
|---|---|---|---|
| Move | Arrow keys / WASD | D-pad / left stick | D-pad |
| Item on A (sword at first); talk, read, open chests | Z or Space | A | A |
| Item on B (shield at first) | X | B or X | B |
| Menu: choose items for A/B | Enter | Start | START |
| Save (in the menu) | Shift | Back | SELECT |
| Options (window size, fullscreen, volume, keys) | F2 | | |
| Fullscreen | F11 | | |
| Music / sound volume | `-` `=` / `[` `]` | | |

The ruin (the dungeon) is in the top-right corner of the overworld. The game
saves automatically at every entrance; on the title screen START continues and
B shows the credits. Desktop saves and settings go to your user data folder
(e.g. `~/.local/share/islet/`). The player README shipped with each release is
[docs/PLAYING.md](docs/PLAYING.md).

## Releases

`cargo xtask dist` builds the Linux tarball, Windows zip, web zip and GBA zip
into `dist/`; `cargo xtask dist <target>` builds just one (`linux`, `windows`,
`web` or `gba`). `cargo xtask smoke` then unpacks and runs each one as on a
fresh machine. There is no macOS build (see docs/DECISIONS.md D-037).

On GitHub, every push to `main` runs `.github/workflows/build.yml`: it builds
the GBA zip (downloadable from the workflow run's page) and publishes the
browser version to GitHub Pages. This needs Pages turned on once: Settings →
Pages → Source: "GitHub Actions". The Linux and Windows archives are built
locally only.

## License

Code: MIT OR Apache-2.0, at your option. Game content (art, maps, sound,
music, text): CC BY 4.0. Art and sound adapted from the CC0 Ninja Adventure
pack stay CC0 in their original form. See [LICENSE](LICENSE) for which files
are covered by which license.
