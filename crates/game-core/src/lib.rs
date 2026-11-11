//! `game-core`: all gameplay rules, shared by every platform.
//!
//! This crate follows the GBA rules in PLAN.md §3. In short: no `std`, no
//! floating point, fixed-size data, and no panics on gameplay paths.
//! Frontends (desktop, web, GBA) feed in `Buttons` once per tick and draw the
//! `FrameView` they get back. They never contain gameplay rules.

// `no_std` means "don't link the Rust standard library". Only `core` (types,
// traits, iterators, maths on integers) is available. This is what lets the
// same code run on a Game Boy Advance, which has no operating system.
#![no_std]
// Lints = compiler/clippy checks. `deny` turns them into hard errors.
#![deny(clippy::float_arithmetic)] // GBA has no FPU: use `Fx` instead.
#![deny(clippy::std_instead_of_core)]
#![deny(clippy::panic, clippy::unwrap_used, clippy::expect_used)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
#![warn(missing_docs)]

pub mod color;
pub mod fx;
pub mod hash;
pub mod input;
pub mod player;
pub mod replay;
pub mod rng;
pub mod view;
pub mod world;

pub use color::Rgb15;
pub use fx::Fx;
pub use input::{Buttons, Input};
pub use view::{BgLayer, FrameView, HudState, SpriteCmd, SpriteId};

use player::Player;
use rng::Rng;
use view::SpriteList;
use world::Room;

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
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Game {
    frame: u32,
    rng: Rng,
    input: Input,
    room: Room,
    player: Player,
    hud: HudState,
    /// Rebuilt at the end of every tick; `frame()` hands out a view of it.
    sprites: SpriteList,
}

/// Upper bound for `size_of::<Game>()` (PLAN.md §3.8).
pub const GAME_SIZE_BUDGET: usize = 24 * 1024;
// Fails compilation if `Game` ever grows past the budget.
const _: () = assert!(core::mem::size_of::<Game>() < GAME_SIZE_BUDGET);

/// Where the player starts: tile (7, 4), the middle of the room.
const START_TILE: (i32, i32) = (7, 4);

impl Game {
    /// Create a new game. `seed` comes from the frontend (e.g. the clock on
    /// desktop); the core itself never reads time or OS randomness.
    pub fn new(seed: u32) -> Self {
        let m = i32::from(METATILE);
        let mut g = Game {
            frame: 0,
            rng: Rng::new(seed),
            input: Input::default(),
            room: world::TEST_ROOM,
            player: Player::new(START_TILE.0 * m, START_TILE.1 * m),
            hud: HudState { health: 6, max_health: 6 },
            sprites: SpriteList::new(),
        };
        g.build_sprites();
        g
    }

    /// Advance the simulation by exactly one 1/60 s frame, given the buttons
    /// held during this frame.
    pub fn tick(&mut self, buttons: Buttons) {
        // `wrapping_add` makes overflow explicit and panic-free (§3.11).
        self.frame = self.frame.wrapping_add(1);
        self.input.update(buttons);
        self.player.update(&self.input, &self.room);
        self.build_sprites();
    }

    /// What to draw this frame.
    pub fn frame(&self) -> FrameView<'_> {
        FrameView {
            bg_layers: [Some(BgLayer { tiles: self.room.tiles(), x: 0, y: HUD_H as i16 }), None],
            sprites: self.sprites.as_slice(),
            hud: self.hud,
            fade: 0,
        }
    }

    /// Number of ticks simulated so far.
    pub const fn frame_count(&self) -> u32 {
        self.frame
    }

    /// The player (read-only), for tests and debug overlays.
    pub const fn player(&self) -> &Player {
        &self.player
    }

    /// The current room (read-only).
    pub const fn room(&self) -> &Room {
        &self.room
    }

    /// The random number generator. Not used by gameplay yet; part of the
    /// state so seeds are already plumbed through for later milestones.
    pub fn rng(&mut self) -> &mut Rng {
        &mut self.rng
    }

    /// A fingerprint of the whole simulation state. Replay tests compare it
    /// against a recorded "golden" value: if any rule changes behaviour, the
    /// hash changes. Every field that affects future ticks must be included.
    pub fn state_hash(&self) -> u32 {
        let mut h = hash::StateHasher::new();
        h.u32(self.frame);
        h.u32(self.rng.state());
        h.u16(self.input.held.0);
        h.i32(self.player.x.raw());
        h.i32(self.player.y.raw());
        h.u8(self.player.facing as u8);
        let anim = self.player.anim();
        h.u16(anim.id);
        h.u8(anim.step);
        h.u8(anim.ticks);
        h.u8(self.hud.health);
        h.u8(self.hud.max_health);
        for t in self.room.tiles() {
            h.u8(t.0);
        }
        h.finish()
    }

    fn build_sprites(&mut self) {
        self.sprites.clear();
        let p = &self.player;
        self.sprites.push(SpriteCmd {
            id: SpriteId::PLAYER,
            frame: p.anim().frame(),
            x: clamp_i16(p.x.floor()),
            y: clamp_i16(p.y.floor() + i32::from(HUD_H)),
            flip_x: false,
            priority: 1,
            palette: 0,
        });
    }
}

fn clamp_i16(v: i32) -> i16 {
    v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_counts_frames() {
        let mut g = Game::new(1);
        for _ in 0..120 {
            g.tick(Buttons::NONE);
        }
        assert_eq!(g.frame_count(), 120);
    }

    #[test]
    fn frame_counter_wraps_instead_of_panicking() {
        let mut g = Game::new(1);
        g.frame = u32::MAX;
        g.tick(Buttons::NONE);
        assert_eq!(g.frame_count(), 0);
    }

    #[test]
    fn frame_view_has_room_and_player() {
        let g = Game::new(1);
        let v = g.frame();
        let bg = v.bg_layers[0].unwrap();
        assert_eq!((bg.x, bg.y), (0, 16));
        assert_eq!(v.sprites.len(), 1);
        assert_eq!(v.sprites[0].id, SpriteId::PLAYER);
        // Start tile (7,4) -> screen (112, 64 + 16).
        assert_eq!((v.sprites[0].x, v.sprites[0].y), (112, 80));
    }

    #[test]
    fn hash_changes_with_state() {
        let mut a = Game::new(1);
        let b = Game::new(1);
        assert_eq!(a.state_hash(), b.state_hash());
        a.tick(Buttons::RIGHT);
        assert_ne!(a.state_hash(), b.state_hash());
    }
}
