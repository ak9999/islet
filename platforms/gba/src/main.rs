//! Game Boy Advance frontend (agb).
//!
//! M0: proves the shared `game-core` crate links and runs on the GBA by
//! ticking a `Game` once per frame and filling the screen with a colour that
//! comes from core.

// No standard library and no normal `main`: agb provides the startup code.
#![no_std]
#![no_main]
// Lets `cargo test` run tests inside the emulator via agb's test runner.
#![cfg_attr(test, feature(custom_test_frameworks))]
#![cfg_attr(test, reexport_test_harness_main = "test_main")]
#![cfg_attr(test, test_runner(agb::test_runner::test_runner))]

// agb ships a heap allocator, so `alloc` (Vec, Box) is usable when needed.
extern crate alloc;

use agb::display::Rgb15;
use game_core::{Game, test_pattern};

/// Convert core's colour type to agb's. Both use the GBA's 15-bit layout, so
/// this is a plain copy of the bits.
const fn to_agb(c: game_core::Rgb15) -> Rgb15 {
    Rgb15(c.0)
}

#[agb::entry]
fn main(mut gba: agb::Gba) -> ! {
    // Shows up in mGBA's log window (Tools → View Logs) or on stdout with
    // `mgba-qt -C logToStdout=1`.
    agb::println!(
        "islet: game-core linked, data format v{}",
        game_data::generated::DATA_FORMAT_VERSION
    );

    let mut gfx = gba.graphics.get();

    // With no backgrounds enabled the GBA shows the "backdrop" colour, which
    // is background palette 0, colour 0.
    gfx.set_background_palette_colour(0, 0, to_agb(test_pattern::BACKDROP));

    let mut game = Game::new(0x1515_7e7e);
    loop {
        game.tick();
        // `commit` waits for vertical blank, so this loop runs at ~59.73 Hz.
        gfx.frame().commit();
    }
}
