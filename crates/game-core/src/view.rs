//! What frontends draw: the read-only `FrameView` (PLAN.md §6).
//!
//! All positions are in *screen* pixels (0..240, 0..160), so frontends never
//! need to know about the HUD offset or game rules.

use crate::world::{ROOM_TILES, TileId};

/// Hardware sprite budget per frame (§3.5).
pub const MAX_SPRITES: usize = 64;

/// Which sprite sheet a sprite uses (`game_data::sprites::*`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct SpriteId(pub u16);

impl SpriteId {
    /// The player character.
    pub const PLAYER: SpriteId = SpriteId(game_data::sprites::PLAYER);
}

/// One sprite to draw.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct SpriteCmd {
    /// Graphic.
    pub id: SpriteId,
    /// Frame index within the sheet (numbered row by row).
    pub frame: u8,
    /// Screen x of the top-left corner.
    pub x: i16,
    /// Screen y of the top-left corner.
    pub y: i16,
    /// Mirror horizontally.
    pub flip_x: bool,
    /// 0 = in front of everything; higher = further back.
    pub priority: u8,
    /// Palette slot (GBA sprite palette bank).
    pub palette: u8,
}

/// A room's tilemap placed on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BgLayer<'a> {
    /// Tiles, row by row (15×9).
    pub tiles: &'a [TileId; ROOM_TILES],
    /// Screen x of the room's top-left corner.
    pub x: i16,
    /// Screen y of the room's top-left corner.
    pub y: i16,
    /// The room's position within its map, in metatiles (room x × 15,
    /// room y × 9). Renderers that keep one big wrapping tilemap (the GBA)
    /// use it to give every room a stable place, so a scroll only writes the
    /// newly visible room once.
    pub map_x: i16,
    /// See `map_x`.
    pub map_y: i16,
}

/// HUD contents.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct HudState {
    /// Current health in half-hearts.
    pub health: u8,
    /// Maximum health in half-hearts.
    pub max_health: u8,
    /// Gems collected.
    pub gems: u16,
}

/// Everything a frontend needs to draw one frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FrameView<'a> {
    /// Up to two rooms (two are visible during a scroll transition, M3).
    /// Draw index 0 first.
    pub bg_layers: [Option<BgLayer<'a>>; 2],
    /// Sprites, already sorted: draw in order (later ones on top).
    pub sprites: &'a [SpriteCmd],
    /// HUD.
    pub hud: HudState,
    /// Darkens the world (backgrounds and sprites, not the UI layer):
    /// 0 = normal, 16 = black.
    pub fade: u8,
    /// HUD and menus: 30×20 UI tile ids (`game_data::ui`), 0 = empty.
    /// Drawn on top of everything.
    pub ui: &'a [u8; crate::ui::UI_CELLS],
}

/// Sounds to start this frame and the music that should be playing.
/// Returned by `Game::drain_audio`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct AudioEvents {
    /// Bit `n` set = play sound effect `n` (`game_data::audio::sfx::*`).
    pub sfx: u32,
    /// Track that should be playing (`game_data::audio::music::*`, 0 = none).
    pub music: u8,
}

impl AudioEvents {
    /// The sound effect ids to start.
    pub fn sounds(&self) -> impl Iterator<Item = u8> + '_ {
        (0..32u8).filter(|i| self.sfx & (1 << i) != 0)
    }
}

/// A fixed-capacity sprite list (no heap).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct SpriteList {
    cmds: [SpriteCmd; MAX_SPRITES],
    len: u8,
}

impl SpriteList {
    /// Empty list.
    pub const fn new() -> Self {
        SpriteList {
            cmds: [SpriteCmd {
                id: SpriteId(0),
                frame: 0,
                x: 0,
                y: 0,
                flip_x: false,
                priority: 0,
                palette: 0,
            }; MAX_SPRITES],
            len: 0,
        }
    }

    /// Remove all sprites.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Add a sprite. Returns false (and drops it) if the budget is full.
    pub fn push(&mut self, cmd: SpriteCmd) -> bool {
        match self.cmds.get_mut(usize::from(self.len)) {
            Some(slot) => {
                *slot = cmd;
                self.len += 1;
                true
            }
            None => false,
        }
    }

    /// The sprites added so far.
    pub fn as_slice(&self) -> &[SpriteCmd] {
        self.cmds.get(..usize::from(self.len)).unwrap_or(&[])
    }
}

impl Default for SpriteList {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_list_caps_at_budget() {
        let mut l = SpriteList::new();
        for _ in 0..MAX_SPRITES {
            assert!(l.push(SpriteCmd::default()));
        }
        assert!(!l.push(SpriteCmd::default()));
        assert_eq!(l.as_slice().len(), MAX_SPRITES);
        l.clear();
        assert!(l.as_slice().is_empty());
    }
}
