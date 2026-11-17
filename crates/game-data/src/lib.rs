//! `game-data`: read-only game content as `&'static` data (lives in ROM on the
//! GBA). Everything under `generated/` is written by `cargo xtask assets`
//! from `assets/manifest.toml`; do not edit it by hand. The few types the
//! generated code refers to are defined here.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

pub mod generated;

pub use generated::{audio, maps, sprites, text, tiles, ui};

/// `tiles::FLAGS` bit: the tile blocks movement.
pub const TILE_SOLID: u8 = 1 << 0;
/// `tiles::FLAGS` bit: a hole; the player falls in.
pub const TILE_PIT: u8 = 1 << 1;
/// `tiles::FLAGS` bit: the grapple can latch onto it.
pub const TILE_HOOK: u8 = 1 << 2;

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

/// Tiles in one room (15×9).
pub const ROOM_TILES: usize = 15 * 9;

/// One room as stored in ROM.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RoomData {
    /// Metatile ids, row by row.
    pub tiles: [u8; ROOM_TILES],
    /// Collision flags per cell (`TILE_SOLID`, …), with the map's collision
    /// layer already applied.
    pub flags: [u8; ROOM_TILES],
}

/// Where the player can appear (target of warps, game start).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spawn {
    /// Room index within the map (row-major).
    pub room: u8,
    /// Sprite top-left x in room pixels.
    pub x: u8,
    /// Sprite top-left y in room pixels.
    pub y: u8,
    /// 0 down, 1 up, 2 left, 3 right.
    pub facing: u8,
}

/// Touching this rectangle sends the player to another map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Warp {
    /// Room index within the map.
    pub room: u8,
    /// Rectangle in room pixels.
    pub x: u8,
    /// Rectangle in room pixels.
    pub y: u8,
    /// Rectangle width.
    pub w: u8,
    /// Rectangle height.
    pub h: u8,
    /// Target map (`maps::*`).
    pub map: u8,
    /// Target spawn index in that map.
    pub spawn: u8,
}

/// Something placed in a room (enemy, NPC, chest, …). What `a` and `b`
/// mean depends on `kind` (see `things`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing {
    /// Room index within the map.
    pub room: u8,
    /// Top-left x in room pixels.
    pub x: u8,
    /// Top-left y in room pixels.
    pub y: u8,
    /// What it is.
    pub kind: u8,
    /// Kind-specific parameter.
    pub a: u16,
    /// Kind-specific parameter.
    pub b: u16,
}

/// A map: a grid of rooms plus what's placed in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MapData {
    /// Width in rooms.
    pub rooms_w: u8,
    /// Height in rooms.
    pub rooms_h: u8,
    /// Rooms, row by row.
    pub rooms: &'static [RoomData],
    /// Spawn points.
    pub spawns: &'static [Spawn],
    /// Warps.
    pub warps: &'static [Warp],
    /// Placed things.
    pub things: &'static [Thing],
}

impl MapData {
    /// Room at room coordinates, if inside the map.
    pub fn room(&self, rx: i32, ry: i32) -> Option<&'static RoomData> {
        if rx < 0 || ry < 0 || rx >= i32::from(self.rooms_w) || ry >= i32::from(self.rooms_h) {
            return None;
        }
        self.rooms.get((ry * i32::from(self.rooms_w) + rx) as usize)
    }
}

/// `Thing::kind` values and their parameters. The asset pipeline turns Tiled
/// objects into these (see `tools/assetc/src/maps.rs`, `thing_code`).
pub mod things {
    /// An enemy; `a` = `enemy::*`.
    pub const ENEMY: u8 = 1;
    /// A villager you can talk to; `a` = text id, `b` = `npc::*` look.
    pub const NPC: u8 = 2;
    /// A readable sign (on a solid sign tile); `a` = text id.
    pub const SIGN: u8 = 3;
    /// A chest (on a `CHEST` tile); `a` = `contents::*`, `b` = flag.
    pub const CHEST: u8 = 4;
    /// A locked door (on a `KEY_DOOR` tile); `b` = flag (set = unlocked).
    pub const KEY_DOOR: u8 = 5;
    /// A shutter door (map tile = how it looks when open, except `SWITCH`
    /// mode where the map shows it closed); `a` = `shutter::*`.
    pub const SHUTTER: u8 = 6;
    /// A floor switch (on a `SWITCH` tile): pressed while a block is on it.
    pub const SWITCH: u8 = 7;
    /// A push block (placed on a floor tile).
    pub const BLOCK: u8 = 8;

    /// Chest contents (`Thing::a` when `kind == CHEST`).
    pub mod contents {
        /// A small key.
        pub const KEY: u16 = 0;
        /// The grapple (dungeon item).
        pub const GRAPPLE: u16 = 1;
        /// A heart container.
        pub const HEART: u16 = 2;
        /// 20 gems.
        pub const GEMS: u16 = 3;
    }

    /// Shutter modes (`Thing::a` when `kind == SHUTTER`).
    pub mod shutter {
        /// Open while a block is on the room's switch.
        pub const SWITCH: u16 = 0;
        /// Closed while enemies are alive in the room ("doors shut behind you").
        pub const CLEAR: u16 = 1;
        /// Always closed from inside the room (you can only come in).
        pub const ONEWAY: u16 = 2;
    }

    /// NPC looks (`Thing::b` when `kind == NPC`).
    pub mod npc {
        /// Old man.
        pub const OLDMAN: u16 = 0;
        /// Woman.
        pub const WOMAN: u16 = 1;
        /// Villager.
        pub const VILLAGER: u16 = 2;
    }

    /// Enemy types (`Thing::a` when `kind == ENEMY`).
    pub mod enemy {
        /// Wanders randomly.
        pub const SLIME: u16 = 0;
        /// Charges when the player lines up with it.
        pub const BEAST: u16 = 1;
        /// Shoots rocks.
        pub const OCTOPUS: u16 = 2;
        /// Mini-boss: jumps at the player. `b` = flag (set = defeated).
        pub const FROG: u16 = 3;
        /// Boss: walks and throws rocks. `b` = flag; `b + 1` = its heart
        /// container taken.
        pub const CYCLOPS: u16 = 4;
    }
}
