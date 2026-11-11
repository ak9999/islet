//! Rooms, tiles and tile collision.
//!
//! Coordinates here are *playfield* pixels: (0,0) is the top-left of the room,
//! just below the HUD. A room is 15×9 metatiles of 16×16 px = 240×144 px.

use crate::{METATILE, ROOM_H, ROOM_W};
use game_data::tiles;

/// Number of metatiles in one room.
pub const ROOM_TILES: usize = (ROOM_W as usize) * (ROOM_H as usize);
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

/// One room's tiles, row by row (`index = y * ROOM_W + x`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Room {
    tiles: [TileId; ROOM_TILES],
}

impl Room {
    /// Build a room from ASCII art at compile time:
    ///
    /// | char | tile | | char | tile |
    /// |---|---|---|---|---|
    /// | `.` | grass | | `#` | bush |
    /// | `1`-`4` | grass variants | | `o` | boulder |
    /// | `,` | flowers | | `A` `B` / `C` `D` | 2×2 tree (top / bottom halves) |
    ///
    /// Any other character becomes a bush.
    pub const fn from_ascii(rows: &[&[u8; ROOM_W as usize]; ROOM_H as usize]) -> Room {
        let mut tiles = [TileId::GRASS; ROOM_TILES];
        let mut y = 0;
        while y < ROOM_H as usize {
            let mut x = 0;
            while x < ROOM_W as usize {
                tiles[y * ROOM_W as usize + x] = match rows[y][x] {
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

    /// Tile at metatile coordinates. Outside the room is `OUTSIDE` (solid),
    /// so nothing can walk off the edge (M3 turns edges into transitions).
    pub fn tile(&self, tx: i32, ty: i32) -> TileId {
        if tx < 0 || ty < 0 || tx >= i32::from(ROOM_W) || ty >= i32::from(ROOM_H) {
            return TileId::OUTSIDE;
        }
        let i = (ty * i32::from(ROOM_W) + tx) as usize;
        self.tiles.get(i).copied().unwrap_or(TileId::OUTSIDE)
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

/// The hard-coded test room (until Tiled maps arrive in M3). The boulders in
/// row 5 leave a one-tile gap at column 9 to exercise corner nudging; the
/// tree and bush pillars test sliding along edges. Flowers and grass variants
/// are decoration only (walkable).
pub const TEST_ROOM: Room = Room::from_ascii(&[
    b"###############",
    b"#..1.....,..2.#",
    b"#.,AB.....#...#",
    b"#..CD..3..#.,.#",
    b"#.4..........1#",
    b"#..,....o.o...#",
    b"#2..#.........#",
    b"#...#..,....###",
    b"###############",
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_room_layout() {
        assert_eq!(TEST_ROOM.tile(0, 0), TileId::BUSH);
        assert_eq!(TEST_ROOM.tile(1, 1), TileId::GRASS);
        assert_eq!(TEST_ROOM.tile(3, 2), TileId::TREE_TL);
        assert_eq!(TEST_ROOM.tile(4, 3), TileId::TREE_BR);
        assert_eq!(TEST_ROOM.tile(8, 5), TileId::ROCK);
        assert_eq!(TEST_ROOM.tile(9, 5), TileId::GRASS);
        assert_eq!(TEST_ROOM.tile(-1, 4), TileId::OUTSIDE);
        assert_eq!(TEST_ROOM.tile(15, 4), TileId::OUTSIDE);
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
        // Inside tile (1,1) only: free.
        assert!(!TEST_ROOM.rect_hits_solid(16, 16, 16, 16));
        // One pixel into the left wall.
        assert!(TEST_ROOM.rect_hits_solid(15, 16, 16, 16));
        // Touching but not overlapping the tree at (3,2) (x 48..64, y 32..48).
        assert!(!TEST_ROOM.rect_hits_solid(32, 32, 16, 16));
        assert!(TEST_ROOM.rect_hits_solid(33, 32, 16, 16));
    }
}
