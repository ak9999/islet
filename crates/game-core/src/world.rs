//! Rooms, tiles and tile collision.
//!
//! Coordinates here are *playfield* pixels: (0,0) is the top-left of the room,
//! just below the HUD. A room is 15×9 metatiles of 16×16 px = 240×144 px.

use crate::{METATILE, ROOM_H, ROOM_W};

/// Number of metatiles in one room.
pub const ROOM_TILES: usize = (ROOM_W as usize) * (ROOM_H as usize);
/// log2(METATILE): pixel → tile is a shift, not a divide (§3.9).
pub const METATILE_SHIFT: u32 = 4;
const _: () = assert!(1 << METATILE_SHIFT == METATILE);

/// Which metatile graphic is in a cell. M1 uses placeholders; the asset
/// pipeline (M2) generates real ids into `game-data`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct TileId(pub u8);

impl TileId {
    /// Walkable ground.
    pub const FLOOR: TileId = TileId(0);
    /// Solid wall.
    pub const WALL: TileId = TileId(1);
    /// Solid rock/obstacle inside a room.
    pub const ROCK: TileId = TileId(2);
}

/// Collision properties of a tile, as bit flags.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct TileFlags(pub u8);

impl TileFlags {
    /// Nothing special.
    pub const NONE: TileFlags = TileFlags(0);
    /// Blocks movement.
    pub const SOLID: TileFlags = TileFlags(1 << 0);

    /// True if every flag in `other` is set.
    pub const fn contains(self, other: TileFlags) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Collision flags for a tile id. Unknown ids are solid (safe default).
pub const fn tile_flags(t: TileId) -> TileFlags {
    match t {
        TileId::FLOOR => TileFlags::NONE,
        _ => TileFlags::SOLID,
    }
}

/// One room's tiles, row by row (`index = y * ROOM_W + x`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Room {
    tiles: [TileId; ROOM_TILES],
}

impl Room {
    /// Build a room from ASCII art at compile time: `#` wall, `o` rock,
    /// `.` floor. Any other character becomes a wall.
    pub const fn from_ascii(rows: &[&[u8; ROOM_W as usize]; ROOM_H as usize]) -> Room {
        let mut tiles = [TileId::FLOOR; ROOM_TILES];
        let mut y = 0;
        while y < ROOM_H as usize {
            let mut x = 0;
            while x < ROOM_W as usize {
                tiles[y * ROOM_W as usize + x] = match rows[y][x] {
                    b'.' => TileId::FLOOR,
                    b'o' => TileId::ROCK,
                    _ => TileId::WALL,
                };
                x += 1;
            }
            y += 1;
        }
        Room { tiles }
    }

    /// All tiles, for drawing.
    pub const fn tiles(&self) -> &[TileId; ROOM_TILES] {
        &self.tiles
    }

    /// Tile at metatile coordinates. Outside the room counts as wall, so
    /// nothing can walk off the edge (M3 turns edges into room transitions).
    pub fn tile(&self, tx: i32, ty: i32) -> TileId {
        if tx < 0 || ty < 0 || tx >= i32::from(ROOM_W) || ty >= i32::from(ROOM_H) {
            return TileId::WALL;
        }
        let i = (ty * i32::from(ROOM_W) + tx) as usize;
        self.tiles.get(i).copied().unwrap_or(TileId::WALL)
    }

    /// Does the rectangle (in playfield pixels, `w`/`h` > 0) touch any solid
    /// tile? Checks every tile the rectangle overlaps.
    pub fn rect_hits_solid(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let tx0 = x >> METATILE_SHIFT;
        let ty0 = y >> METATILE_SHIFT;
        let tx1 = (x + w - 1) >> METATILE_SHIFT;
        let ty1 = (y + h - 1) >> METATILE_SHIFT;
        let mut ty = ty0;
        while ty <= ty1 {
            let mut tx = tx0;
            while tx <= tx1 {
                if tile_flags(self.tile(tx, ty)).contains(TileFlags::SOLID) {
                    return true;
                }
                tx += 1;
            }
            ty += 1;
        }
        false
    }
}

/// The hard-coded M1 test room. The rocks at row 5 leave a one-tile gap at
/// column 9 to exercise corner nudging; pillars test sliding along edges.
pub const TEST_ROOM: Room = Room::from_ascii(&[
    b"###############",
    b"#.............#",
    b"#..oo.....#...#",
    b"#..oo.....#...#",
    b"#.............#",
    b"#.......o.o...#",
    b"#...#.........#",
    b"#...#.......###",
    b"###############",
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_room_layout() {
        assert_eq!(TEST_ROOM.tile(0, 0), TileId::WALL);
        assert_eq!(TEST_ROOM.tile(1, 1), TileId::FLOOR);
        assert_eq!(TEST_ROOM.tile(3, 2), TileId::ROCK);
        assert_eq!(TEST_ROOM.tile(9, 5), TileId::FLOOR);
        assert_eq!(TEST_ROOM.tile(-1, 4), TileId::WALL);
        assert_eq!(TEST_ROOM.tile(15, 4), TileId::WALL);
    }

    #[test]
    fn rect_collision() {
        // Inside tile (1,1) only: free.
        assert!(!TEST_ROOM.rect_hits_solid(16, 16, 16, 16));
        // One pixel into the left wall.
        assert!(TEST_ROOM.rect_hits_solid(15, 16, 16, 16));
        // Touching but not overlapping the rock at (3,2) (x 48..64, y 32..48).
        assert!(!TEST_ROOM.rect_hits_solid(32, 32, 16, 16));
        assert!(TEST_ROOM.rect_hits_solid(33, 32, 16, 16));
    }
}
