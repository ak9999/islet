//! `game-core`: all gameplay rules, shared by every platform.
//!
//! This crate follows the GBA rules in PLAN.md §3. In short: no `std`, no
//! floating point, fixed-size data, and no panics on gameplay paths.
//! Frontends (desktop, web, GBA) only *read* what this crate produces.

// `no_std` means "don't link the Rust standard library". Only `core` (types,
// traits, iterators, maths on integers) is available. This is what lets the
// same code run on a Game Boy Advance, which has no operating system.
#![no_std]
// Lints = compiler/clippy checks. `deny` turns them into hard errors.
#![deny(clippy::float_arithmetic)] // GBA has no FPU: use fixed-point instead.
#![deny(clippy::std_instead_of_core)]
#![deny(clippy::panic, clippy::unwrap_used, clippy::expect_used)]
#![warn(missing_docs)]

pub mod color;
pub mod test_pattern;

pub use color::Rgb15;

/// Logical screen width in pixels (GBA native).
pub const SCREEN_W: u16 = 240;
/// Logical screen height in pixels (GBA native).
pub const SCREEN_H: u16 = 160;
/// Height of the HUD strip at the top of the screen.
pub const HUD_H: u16 = 16;
/// Size of one metatile (a 2×2 block of 8×8 hardware tiles).
pub const METATILE: u16 = 16;
/// Room width in metatiles.
pub const ROOM_W: u16 = 15;
/// Room height in metatiles.
pub const ROOM_H: u16 = 9;
/// Simulation rate. `Game::tick` advances exactly one of these frames.
pub const TICKS_PER_SECOND: u32 = 60;

// Compile-time sanity check: HUD + one room fills the screen exactly.
const _: () = assert!(HUD_H + ROOM_H * METATILE == SCREEN_H);
const _: () = assert!(ROOM_W * METATILE == SCREEN_W);

/// The entire game state. Everything lives inline (fixed size, no heap), so
/// the GBA can keep it in work RAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    frame: u32,
    seed: u32,
}

/// Upper bound for `size_of::<Game>()` (PLAN.md §3.8).
pub const GAME_SIZE_BUDGET: usize = 24 * 1024;
// Fails compilation if `Game` ever grows past the budget.
const _: () = assert!(core::mem::size_of::<Game>() < GAME_SIZE_BUDGET);

impl Game {
    /// Create a new game. `seed` comes from the frontend (e.g. the clock on
    /// desktop); the core itself never reads time or OS randomness.
    pub const fn new(seed: u32) -> Self {
        Self { frame: 0, seed }
    }

    /// Advance the simulation by exactly one 1/60 s frame.
    pub fn tick(&mut self) {
        // `wrapping_add` makes overflow explicit and panic-free (§3.11).
        self.frame = self.frame.wrapping_add(1);
    }

    /// Number of frames simulated so far.
    pub const fn frame_count(&self) -> u32 {
        self.frame
    }

    /// The seed this game was created with.
    pub const fn seed(&self) -> u32 {
        self.seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_counts_frames() {
        let mut g = Game::new(1);
        for _ in 0..120 {
            g.tick();
        }
        assert_eq!(g.frame_count(), 120);
    }

    #[test]
    fn frame_counter_wraps_instead_of_panicking() {
        let mut g = Game { frame: u32::MAX, seed: 0 };
        g.tick();
        assert_eq!(g.frame_count(), 0);
    }
}
