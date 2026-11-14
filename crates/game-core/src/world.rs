//! Rooms, tiles and tile collision.
//!
//! Coordinates here are *playfield* pixels: (0,0) is the top-left of the room,
//! just below the HUD. A room is 15×9 metatiles of 16×16 px = 240×144 px.

use crate::{METATILE, ROOM_H, ROOM_W};
use game_data::tiles;

/// Number of metatiles in one room.
pub const ROOM_TILES: usize = game_data::ROOM_TILES;
const _: () = assert!(ROOM_TILES == (ROOM_W as usize) * (ROOM_H as usize));
/// log2(METATILE): pixel → tile is a shift, not a divide (§3.9).
pub const METATILE_SHIFT: u32 = 4;
const _: () = assert!(1 << METATILE_SHIFT == METATILE);

/// Which metatile is in a cell. The ids and their flags are generated from
/// `assets/manifest.toml` into `game_data::tiles`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct TileId(pub u8);

impl TileId {
    /// Plain grass.
    pub const GRASS: TileId = TileId(tiles::GRASS);
    /// Grass variants (decoration only).
    pub const GRASS_A: TileId = TileId(tiles::GRASS_A);
    /// Grass variant.
    pub const GRASS_B: TileId = TileId(tiles::GRASS_B);
    /// Grass variant.
    pub const GRASS_C: TileId = TileId(tiles::GRASS_C);
    /// Grass variant.
    pub const GRASS_D: TileId = TileId(tiles::GRASS_D);
    /// Flowers (walkable).
    pub const FLOWERS: TileId = TileId(tiles::FLOWERS);
    /// Bush (solid).
    pub const BUSH: TileId = TileId(tiles::BUSH);
    /// Boulder (solid).
    pub const ROCK: TileId = TileId(tiles::ROCK);
    /// 2×2 tree, top-left quarter (solid). Likewise `TREE_TR/BL/BR`.
    pub const TREE_TL: TileId = TileId(tiles::TREE_TL);
    /// Tree, top-right.
    pub const TREE_TR: TileId = TileId(tiles::TREE_TR);
    /// Tree, bottom-left.
    pub const TREE_BL: TileId = TileId(tiles::TREE_BL);
    /// Tree, bottom-right.
    pub const TREE_BR: TileId = TileId(tiles::TREE_BR);
    /// What lies outside the room. Not a real tile; always solid.
    pub const OUTSIDE: TileId = TileId(u8::MAX);
}

/// Collision properties of a tile, as bit flags (same bits as
/// `game_data::tiles::FLAGS`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct TileFlags(pub u8);

impl TileFlags {
    /// Nothing special.
    pub const NONE: TileFlags = TileFlags(0);
    /// Blocks movement.
    pub const SOLID: TileFlags = TileFlags(game_data::TILE_SOLID);

    /// True if every flag in `other` is set.
    pub const fn contains(self, other: TileFlags) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Collision flags for a tile id. Unknown ids are solid (safe default).
pub fn tile_flags(t: TileId) -> TileFlags {
    tiles::FLAGS.get(usize::from(t.0)).map_or(TileFlags::SOLID, |&f| TileFlags(f))
}

/// Anything the player can collide with, answered per metatile.
pub trait Collide {
    /// Is the metatile at (tx, ty) solid? Coordinates are relative to the
    /// current room and may be outside it.
    fn solid_tile(&self, tx: i32, ty: i32) -> bool;

    /// Does the rectangle (in room pixels, `w`/`h` > 0) touch any solid
    /// tile? Checks every tile the rectangle overlaps.
    fn rect_hits_solid(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let tx0 = x >> METATILE_SHIFT;
        let ty0 = y >> METATILE_SHIFT;
        let tx1 = (x + w - 1) >> METATILE_SHIFT;
        let ty1 = (y + h - 1) >> METATILE_SHIFT;
        (ty0..=ty1).any(|ty| (tx0..=tx1).any(|tx| self.solid_tile(tx, ty)))
    }
}

fn in_room(tx: i32, ty: i32) -> Option<usize> {
    if tx < 0 || ty < 0 || tx >= i32::from(ROOM_W) || ty >= i32::from(ROOM_H) {
        return None;
    }
    Some((ty * i32::from(ROOM_W) + tx) as usize)
}

/// One room's tiles and collision flags, row by row
/// (`index = y * ROOM_W + x`). This is a RAM copy, so later milestones can
/// change it (opened doors, cut bushes) without touching the ROM data.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Room {
    tiles: [TileId; ROOM_TILES],
    flags: [u8; ROOM_TILES],
}

impl Room {
    /// Copy a room out of the generated map data.
    pub fn from_data(d: &game_data::RoomData) -> Room {
        Room { tiles: d.tiles.map(TileId), flags: d.flags }
    }

    /// Build a room from ASCII art (used by unit tests):
    ///
    /// | char | tile | | char | tile |
    /// |---|---|---|---|---|
    /// | `.` | grass | | `#` | bush |
    /// | `1`-`4` | grass variants | | `o` | boulder |
    /// | `,` | flowers | | `A` `B` / `C` `D` | 2×2 tree (top / bottom halves) |
    ///
    /// Any other character becomes a bush. Flags come from the tile table.
    pub fn from_ascii(rows: &[&[u8; ROOM_W as usize]; ROOM_H as usize]) -> Room {
        let mut tiles = [TileId::GRASS; ROOM_TILES];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.iter().enumerate() {
                tiles[y * ROOM_W as usize + x] = match ch {
                    b'.' => TileId::GRASS,
                    b'1' => TileId::GRASS_A,
                    b'2' => TileId::GRASS_B,
                    b'3' => TileId::GRASS_C,
                    b'4' => TileId::GRASS_D,
                    b',' => TileId::FLOWERS,
                    b'o' => TileId::ROCK,
                    b'A' => TileId::TREE_TL,
                    b'B' => TileId::TREE_TR,
                    b'C' => TileId::TREE_BL,
                    b'D' => TileId::TREE_BR,
                    _ => TileId::BUSH,
                };
            }
        }
        Room { tiles, flags: tiles.map(|t| tile_flags(t).0) }
    }

    /// All tiles, for drawing.
    pub const fn tiles(&self) -> &[TileId; ROOM_TILES] {
        &self.tiles
    }

    /// All flags (for hashing/saving).
    pub const fn flags(&self) -> &[u8; ROOM_TILES] {
        &self.flags
    }

    /// Tile at metatile coordinates; `OUTSIDE` beyond the edges.
    pub fn tile(&self, tx: i32, ty: i32) -> TileId {
        in_room(tx, ty).and_then(|i| self.tiles.get(i)).copied().unwrap_or(TileId::OUTSIDE)
    }

    /// Change one cell (tile and flags). Ignored outside the room.
    pub fn set(&mut self, tx: i32, ty: i32, tile: TileId, flags: TileFlags) {
        if let Some(i) = in_room(tx, ty)
            && let (Some(t), Some(f)) = (self.tiles.get_mut(i), self.flags.get_mut(i))
        {
            *t = tile;
            *f = flags.0;
        }
    }

    /// Flags at metatile coordinates (`SOLID` beyond the edges).
    pub fn flags_at(&self, tx: i32, ty: i32) -> TileFlags {
        in_room(tx, ty).and_then(|i| self.flags.get(i)).map_or(TileFlags::SOLID, |&f| TileFlags(f))
    }
}

/// A standalone room: everything beyond its edges is solid.
impl Collide for Room {
    fn solid_tile(&self, tx: i32, ty: i32) -> bool {
        self.flags_at(tx, ty).contains(TileFlags::SOLID)
    }
}

/// The current room inside its map: beyond an edge, collision comes from the
/// neighbouring room (ROM data), so walls line up across rooms and the player
/// can only walk off an edge where the neighbour is open. Map edges are solid.
pub struct Area<'a> {
    /// The current room (RAM copy).
    pub room: &'a Room,
    /// The map it belongs to.
    pub map: &'static game_data::MapData,
    /// Room coordinates of `room` within the map.
    pub rx: i32,
    /// Room coordinates of `room` within the map.
    pub ry: i32,
    /// Persistence flags: an unlocked door in a neighbouring room is open.
    pub flags: &'a [u8; crate::dungeon::FLAG_BYTES],
}

impl Collide for Area<'_> {
    fn solid_tile(&self, tx: i32, ty: i32) -> bool {
        let (w, h) = (i32::from(ROOM_W), i32::from(ROOM_H));
        if in_room(tx, ty).is_some() {
            return self.room.solid_tile(tx, ty);
        }
        // Which neighbour, and where in it? Compared instead of divided: the
        // player is never more than one room away.
        let (dx, lx) = if tx < 0 {
            (-1, tx + w)
        } else if tx >= w {
            (1, tx - w)
        } else {
            (0, tx)
        };
        let (dy, ly) = if ty < 0 {
            (-1, ty + h)
        } else if ty >= h {
            (1, ty - h)
        } else {
            (0, ty)
        };
        let (nx, ny) = (self.rx + dx, self.ry + dy);
        let solid = match (self.map.room(nx, ny), in_room(lx, ly)) {
            (Some(n), Some(i)) => n.flags.get(i).is_none_or(|f| f & game_data::TILE_SOLID != 0),
            _ => return true,
        };
        // A locked door that has been opened is open from this side too.
        let nroom = (ny * i32::from(self.map.rooms_w) + nx) as u8;
        let opened = |t: &game_data::Thing| {
            t.kind == game_data::things::KEY_DOOR
                && t.room == nroom
                && (i32::from(t.x) >> 4, i32::from(t.y) >> 4) == (lx, ly)
                && self.flags.get(usize::from(t.b >> 3)).is_some_and(|b| b & (1 << (t.b & 7)) != 0)
        };
        solid && !self.map.things.iter().any(opened)
    }
}

/// The M1/M2 movement test room, for unit tests (the same layout is the
/// `TESTROOM` map used by the golden replay).
pub fn test_room() -> Room {
    Room::from_ascii(&[
        b"###############",
        b"#..1.....,..2.#",
        b"#.,AB.....#...#",
        b"#..CD..3..#.,.#",
        b"#.4..........1#",
        b"#..,....o.o...#",
        b"#2..#.........#",
        b"#...#..,....###",
        b"###############",
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_room_layout() {
        let room = test_room();
        assert_eq!(room.tile(0, 0), TileId::BUSH);
        assert_eq!(room.tile(1, 1), TileId::GRASS);
        assert_eq!(room.tile(3, 2), TileId::TREE_TL);
        assert_eq!(room.tile(4, 3), TileId::TREE_BR);
        assert_eq!(room.tile(8, 5), TileId::ROCK);
        assert_eq!(room.tile(9, 5), TileId::GRASS);
        assert_eq!(room.tile(-1, 4), TileId::OUTSIDE);
        assert_eq!(room.tile(15, 4), TileId::OUTSIDE);
    }

    #[test]
    fn flags_come_from_generated_data() {
        for t in [TileId::BUSH, TileId::ROCK, TileId::TREE_TL, TileId::TREE_BR, TileId::OUTSIDE] {
            assert!(tile_flags(t).contains(TileFlags::SOLID), "{t:?}");
        }
        for t in [TileId::GRASS, TileId::GRASS_D, TileId::FLOWERS] {
            assert!(!tile_flags(t).contains(TileFlags::SOLID), "{t:?}");
        }
    }

    #[test]
    fn rect_collision() {
        let room = test_room();
        // Inside tile (1,1) only: free.
        assert!(!room.rect_hits_solid(16, 16, 16, 16));
        // One pixel into the left wall.
        assert!(room.rect_hits_solid(15, 16, 16, 16));
        // Touching but not overlapping the tree at (3,2) (x 48..64, y 32..48).
        assert!(!room.rect_hits_solid(32, 32, 16, 16));
        assert!(room.rect_hits_solid(33, 32, 16, 16));
    }

    #[test]
    fn area_looks_into_neighbouring_rooms() {
        use game_data::maps;
        let map = &maps::MAPS[usize::from(maps::OVERWORLD)];
        // Room (1,1) is the village; its left edge has an opening at rows 3-5.
        let room = Room::from_data(map.room(1, 1).unwrap());
        let area = Area { room: &room, map, rx: 1, ry: 1, flags: &[0; 32] };
        assert!(!area.solid_tile(-1, 4), "opening into room (0,1)");
        assert!(area.solid_tile(-1, 0), "bush border of room (0,1)");
        // The top-left room has nothing above or left of it.
        let room = Room::from_data(map.room(0, 0).unwrap());
        let area = Area { room: &room, map, rx: 0, ry: 0, flags: &[0; 32] };
        assert!(area.solid_tile(4, -1));
        assert!(area.solid_tile(-1, 4));
    }
}
