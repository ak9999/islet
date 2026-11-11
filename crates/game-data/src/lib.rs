//! `game-data`: read-only game content as `&'static` data (lives in ROM on the
//! GBA). Everything under `generated/` is written by `cargo xtask assets`
//! from `assets/manifest.toml`; do not edit it by hand. The few types the
//! generated code refers to are defined here.
#![no_std]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

pub mod generated;

pub use generated::{sprites, tiles};

/// `tiles::FLAGS` bit: the tile blocks movement.
pub const TILE_SOLID: u8 = 1 << 0;

/// An animation: show each frame of `frames` for `ticks` ticks, then loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Anim {
    /// Sprite sheet id (`sprites::*`).
    pub sprite: u16,
    /// Frame indices into the sheet.
    pub frames: &'static [u8],
    /// Ticks per frame (≥ 1).
    pub ticks: u8,
}
