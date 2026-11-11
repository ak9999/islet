//! `game-data`: read-only game content as `&'static` data (lives in ROM on the
//! GBA). Everything under `generated/` is written by `cargo xtask assets`;
//! do not edit it by hand.
#![no_std]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

pub mod generated;
