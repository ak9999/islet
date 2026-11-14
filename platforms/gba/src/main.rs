//! Game Boy Advance frontend (agb).
//!
//! M1: reads the GBA buttons and ticks the shared `Game` once per frame. The
//! screen is still just the backdrop colour; drawing the `FrameView` with
//! backgrounds and sprites is milestone M4.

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
use agb::input::{Button, ButtonController};
use game_core::{Buttons, Game};

/// Convert core's colour type to agb's. Both use the GBA's 15-bit layout, so
/// this is a plain copy of the bits.
const fn to_agb(c: game_core::Rgb15) -> Rgb15 {
    Rgb15(c.0)
}

/// agb's `Button` values use the same bits as `game_core::Buttons`.
fn read_buttons(input: &ButtonController) -> Buttons {
    const ALL: [Button; 10] = [
        Button::A,
        Button::B,
        Button::Select,
        Button::Start,
        Button::Right,
        Button::Left,
        Button::Up,
        Button::Down,
        Button::R,
        Button::L,
    ];
    let mut bits = 0u16;
    for b in ALL {
        if input.is_pressed(b) {
            bits |= b as u16;
        }
    }
    Buttons(bits)
}

/// With `--features replay-check`: play the golden M1 replay at boot and log
/// the hash, to prove the GBA simulates exactly like desktop and the tests.
#[cfg(feature = "replay-check")]
fn replay_check() {
    let text = include_str!("../../../crates/game-core/tests/replays/m1_walk.replay");
    let mut game = match game_core::replay::new_game(text, 0) {
        Ok(g) => g,
        Err(e) => {
            agb::println!("replay-check: {}", e);
            return;
        }
    };
    match game_core::replay::play(&mut game, text) {
        Ok(ticks) => {
            agb::println!("replay-check: {} ticks, state hash 0x{:08x}", ticks, game.state_hash())
        }
        Err(e) => agb::println!("replay-check: {}", e),
    }
}

#[agb::entry]
fn main(mut gba: agb::Gba) -> ! {
    // Shows up in mGBA's log window (Tools → View Logs) or on stdout with
    // `mgba-qt -C logToStdout=1`.
    agb::println!(
        "islet: game-core linked, data format v{}",
        game_data::generated::DATA_FORMAT_VERSION
    );
    #[cfg(feature = "replay-check")]
    replay_check();

    let mut gfx = gba.graphics.get();

    // With no backgrounds enabled the GBA shows the "backdrop" colour, which
    // is background palette 0, colour 0.
    gfx.set_background_palette_colour(0, 0, to_agb(game_core::color::BACKDROP));

    let mut input = ButtonController::new();
    let mut game = Game::new(0x1515_7e7e);
    loop {
        input.update();
        game.tick(read_buttons(&input));
        // `commit` waits for vertical blank, so this loop runs at ~59.73 Hz.
        gfx.frame().commit();
    }
}
