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

## D-004 — macroquad audio feature off until M8

macroquad is used with `default-features = false`. Its audio backend needs the
ALSA development package (`libasound.so`) to link on Linux, which isn't
installed here, and nothing plays sound before M8. **Revisit in M8:** enable the
`audio` feature, and install `alsa-lib-devel` (Fedora) / `libasound2-dev`
(Debian) locally; CI already installs it.

## D-005 — Windows cross-compiling with zig instead of MinGW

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
