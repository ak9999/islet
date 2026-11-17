//! Dungeon mechanics (M7): persistence flags, chests, small keys and locked
//! doors, shutters, push blocks and floor switches, pits, and the grapple.
//! A child module of the crate root, so it can use `Game`'s private fields.

use crate::entity::{Entity, Kind};
use crate::fx::Fx;
use crate::items::Item;
use crate::modes::Dialogue;
use crate::player::Dir;
use crate::world::{Collide, Room, TileFlags, TileId};
use crate::{Buttons, Game, Mode};
use game_data::{TILE_HOOK, TILE_PIT, TILE_SOLID, Thing, text, things, tiles};

/// Ticks of pushing against a locked door before a key is used.
const DOOR_PUSH_TICKS: u8 = 12;
/// Ticks of pushing against a block before it slides.
const BLOCK_PUSH_TICKS: u8 = 16;
/// Ticks of pushing a locked door without a key before the hint appears.
const LOCKED_HINT_TICKS: u8 = 40;
/// Falling into a pit.
pub const FALL_TICKS: u8 = 32;
/// Grapple: reach, and speeds (px per tick).
const HOOK_RANGE: i32 = 96;
const HOOK_SPEED: i32 = 4;
const HOOK_RETURN_SPEED: i32 = 6;
const ZIP_SPEED: Fx = Fx::from_raw(1024); // 4 px/tick

/// Number of persistence flag bytes (256 flags).
pub const FLAG_BYTES: usize = 32;
const _: () = assert!(game_data::maps::FLAG_COUNT as usize <= FLAG_BYTES * 8);

/// Grapple state.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Hook {
    /// 0 = idle, 1 = flying out, 2 = coming back, 3 = pulling the player.
    pub phase: u8,
    /// Distance of the hook tip from where it was fired.
    pub dist: i32,
    /// Direction it was fired in.
    pub dir: Dir,
    /// Where it was fired from (player hurtbox centre).
    pub origin: (i32, i32),
}

impl Hook {
    /// The hook tip position.
    pub fn tip(&self) -> (i32, i32) {
        let (vx, vy) = self.dir.vector();
        (self.origin.0 + vx * self.dist, self.origin.1 + vy * self.dist)
    }
}

/// Entities don't walk into pits: to them a pit is a wall.
pub(crate) struct NoPits<'a>(pub(crate) &'a Room);

impl Collide for NoPits<'_> {
    fn solid_tile(&self, tx: i32, ty: i32) -> bool {
        let f = self.0.flags_at(tx, ty).0;
        f & (TILE_SOLID | TILE_PIT) != 0
    }
}

impl Game {
    /// Is persistence flag `id` set?
    pub fn flag(&self, id: u16) -> bool {
        self.flags.get(usize::from(id >> 3)).is_some_and(|b| b & (1 << (id & 7)) != 0)
    }

    pub(crate) fn set_flag(&mut self, id: u16) {
        if let Some(b) = self.flags.get_mut(usize::from(id >> 3)) {
            *b |= 1 << (id & 7);
        }
    }

    fn room_things(&self) -> impl Iterator<Item = &'static Thing> + 'static {
        let room = self.room_index();
        self.map_data().into_iter().flat_map(|m| m.things.iter()).filter(move |t| t.room == room)
    }

    /// Cell coordinates of a thing.
    fn cell(t: &Thing) -> (i32, i32) {
        (i32::from(t.x) >> 4, i32::from(t.y) >> 4)
    }

    fn set_cell(&mut self, (tx, ty): (i32, i32), tile: u8) {
        let flags = game_data::tiles::FLAGS.get(usize::from(tile)).copied().unwrap_or(TILE_SOLID);
        self.room.set(tx, ty, TileId(tile), TileFlags(flags));
    }

    /// Bring a freshly loaded room up to date with the flags: opened chests
    /// and doors, push blocks, a boss's heart container.
    pub(crate) fn apply_room_state(&mut self) {
        for t in self.room_things() {
            match t.kind {
                things::CHEST if self.flag(t.b) => self.set_cell(Self::cell(t), tiles::CHEST_OPEN),
                things::KEY_DOOR if self.flag(t.b) => self.set_cell(Self::cell(t), tiles::D_FLOOR),
                things::ENEMY
                    if t.a == things::enemy::CYCLOPS && self.flag(t.b) && !self.flag(t.b + 1) =>
                {
                    self.spawn_container(t.b + 1);
                }
                _ => {}
            }
        }
        // Blocks occupy their cell.
        let cells: [(i32, i32); crate::entity::MAX_ENTITIES] = core::array::from_fn(|i| {
            let e = &self.entities.slots[i];
            if e.kind == Kind::Block { (e.x.floor() >> 4, e.y.floor() >> 4) } else { (-1, -1) }
        });
        for c in cells.into_iter().filter(|c| c.0 >= 0) {
            let f = self.room.flags_at(c.0, c.1).0 | TILE_SOLID;
            self.room.set(c.0, c.1, self.room.tile(c.0, c.1), TileFlags(f));
        }
        self.update_switches_and_shutters();
    }

    pub(crate) fn spawn_container(&mut self, flag: u16) {
        let mut c = Entity::new(Kind::Container, 112, 56);
        c.flag = flag;
        self.entities.spawn(c);
    }

    /// Switch tiles follow the blocks on them; shutters follow their rule.
    /// A shutter never closes on top of the player.
    fn update_switches_and_shutters(&mut self) {
        let mut pressed = false;
        let switches: [Option<(i32, i32)>; 4] = {
            let mut out = [None; 4];
            for (slot, t) in
                out.iter_mut().zip(self.room_things().filter(|t| t.kind == things::SWITCH))
            {
                *slot = Some(Self::cell(t));
            }
            out
        };
        for cell in switches.into_iter().flatten() {
            let on = self.entities.slots.iter().any(|e| {
                e.kind == Kind::Block
                    && e.state == 0
                    && (e.x.floor() >> 4, e.y.floor() >> 4) == cell
            });
            pressed |= on;
            let want = if on { tiles::SWITCH_DOWN } else { tiles::SWITCH };
            if self.room.tile(cell.0, cell.1).0 != want {
                if on {
                    self.sfx(game_data::audio::sfx::SECRET);
                }
                // Keep the block's solidity on the cell.
                let solid = self.room.flags_at(cell.0, cell.1).0 & TILE_SOLID;
                self.room.set(cell.0, cell.1, TileId(want), TileFlags(solid));
            }
        }
        let enemies = self.entities.enemies() > 0;
        let (px, py, pw, ph) = self.player.hitbox();
        let shutters: [Option<(i32, i32, u16)>; 8] = {
            let mut out = [None; 8];
            for (slot, t) in
                out.iter_mut().zip(self.room_things().filter(|t| t.kind == things::SHUTTER))
            {
                let (x, y) = Self::cell(t);
                *slot = Some((x, y, t.a));
            }
            out
        };
        for (x, y, mode) in shutters.into_iter().flatten() {
            let mut closed = match mode {
                things::shutter::SWITCH => !pressed,
                things::shutter::CLEAR => enemies,
                _ => true,
            };
            let overlaps =
                px < x * 16 + 16 && x * 16 < px + pw && py < y * 16 + 16 && y * 16 < py + ph;
            if overlaps {
                closed = false;
            }
            let want = if closed { tiles::SHUTTER } else { tiles::D_FLOOR };
            if self.room.tile(x, y).0 != want {
                self.set_cell((x, y), want);
                self.sfx(game_data::audio::sfx::DOOR);
            }
        }
    }

    /// The cell just in front of the player and whether the player is
    /// pushing into it (holding only the facing direction).
    fn pushing(&self) -> Option<(i32, i32)> {
        let f = self.player.facing;
        let want = match f {
            Dir::Up => Buttons::UP,
            Dir::Down => Buttons::DOWN,
            Dir::Left => Buttons::LEFT,
            Dir::Right => Buttons::RIGHT,
        };
        let dpad = Buttons::UP | Buttons::DOWN | Buttons::LEFT | Buttons::RIGHT;
        if self.input.held & dpad != want {
            return None;
        }
        let (cx, cy) = self.player.centre();
        let (vx, vy) = f.vector();
        Some(((cx + vx * 10) >> 4, (cy + vy * 10) >> 4))
    }

    /// Per-tick dungeon logic in normal play. May switch mode (falling, a
    /// message).
    pub(crate) fn dungeon_tick(&mut self) -> Option<Mode> {
        self.update_switches_and_shutters();

        // Pushing: locked doors and blocks.
        let mut mode = None;
        match self.pushing() {
            Some(cell) => {
                self.push_ticks = self.push_ticks.saturating_add(1);
                let door = self
                    .room_things()
                    .find(|t| t.kind == things::KEY_DOOR && Self::cell(t) == cell);
                let block = self.entities.slots.iter().position(|e| {
                    e.kind == Kind::Block
                        && e.state == 0
                        && (e.x.floor() >> 4, e.y.floor() >> 4) == cell
                });
                if let Some(d) = door.filter(|d| !self.flag(d.b)) {
                    if self.keys > 0 && self.push_ticks >= DOOR_PUSH_TICKS {
                        self.keys -= 1;
                        self.set_flag(d.b);
                        self.set_cell(cell, tiles::D_FLOOR);
                        self.sfx(game_data::audio::sfx::DOOR);
                        self.push_ticks = 0;
                    } else if self.keys == 0 && self.push_ticks >= LOCKED_HINT_TICKS {
                        self.push_ticks = 0;
                        mode = Some(Mode::Dialogue(Dialogue::new(text::MSG_LOCKED)));
                    }
                } else if let Some(i) = block
                    && self.push_ticks >= BLOCK_PUSH_TICKS
                {
                    self.push_ticks = 0;
                    self.try_push_block(i, cell);
                }
            }
            None => self.push_ticks = 0,
        }
        if mode.is_some() {
            return mode;
        }

        // Pits: the centre of the feet over a hole.
        let (x, y, w, h) = self.player.hitbox();
        let (cx, cy) = (x + (w >> 1), y + (h >> 1));
        if self.room.flags_at(cx >> 4, cy >> 4).0 & TILE_PIT != 0 {
            self.sfx(game_data::audio::sfx::FALL);
            return Some(Mode::Falling { t: 0 });
        }
        None
    }

    fn try_push_block(&mut self, i: usize, (bx, by): (i32, i32)) {
        let dir = self.player.facing;
        let (vx, vy) = dir.vector();
        let (nx, ny) = (bx + vx, by + vy);
        let inside = (1..i32::from(crate::ROOM_W) - 1).contains(&nx)
            && (1..i32::from(crate::ROOM_H) - 1).contains(&ny);
        let f = self.room.flags_at(nx, ny).0;
        if !inside || f & (TILE_SOLID | TILE_PIT) != 0 {
            return;
        }
        // The destination is taken now; the origin frees up (back to the
        // map's own flags for that cell).
        let rom = self
            .map_data()
            .and_then(|m| m.room(self.rx.into(), self.ry.into()))
            .and_then(|r| r.flags.get((by * 15 + bx) as usize).copied())
            .unwrap_or(0);
        self.room.set(nx, ny, self.room.tile(nx, ny), TileFlags(f | TILE_SOLID));
        self.room.set(bx, by, self.room.tile(bx, by), TileFlags(rom));
        let b = &mut self.entities.slots[i];
        (b.state, b.timer, b.dir) = (1, 16, dir);
        self.sfx(game_data::audio::sfx::BLOCK);
    }

    /// Falling into a pit: then back to where the player entered the room,
    /// half a heart lighter.
    pub(crate) fn tick_falling(&mut self, t: u8) -> Mode {
        if t + 1 < FALL_TICKS {
            return Mode::Falling { t: t + 1 };
        }
        self.hud.health = self.hud.health.saturating_sub(1);
        let (x, y, facing) = self.room_entry;
        self.player = crate::player::Player::new_facing(0, 0, facing);
        self.player.teleport(x, y);
        self.player.iframes = crate::player::HURT_TICKS;
        if self.hud.health == 0 { Mode::Dying { t: 0 } } else { Mode::Play }
    }

    /// A chest the player is facing (within reach) that's still closed.
    pub(crate) fn chest_in_front(&self) -> Option<&'static Thing> {
        let (cx, cy) = self.player.centre();
        let (vx, vy) = self.player.facing.vector();
        let cell = ((cx + vx * 16) >> 4, (cy + vy * 16) >> 4);
        self.room_things()
            .find(|t| t.kind == things::CHEST && Self::cell(t) == cell && !self.flag(t.b))
    }

    /// Open a chest: mark it, give its contents, show the message (with the
    /// item held up during it).
    pub(crate) fn open_chest(&mut self, t: &Thing) -> Mode {
        self.set_flag(t.b);
        self.set_cell(Self::cell(t), tiles::CHEST_OPEN);
        let (msg, frame) = match t.a {
            things::contents::KEY => {
                self.keys = self.keys.saturating_add(1);
                (text::MSG_GOT_KEY, 0)
            }
            things::contents::GRAPPLE => {
                self.inventory.give(Item::Grapple);
                (text::MSG_GOT_GRAPPLE, 2)
            }
            things::contents::HEART => {
                self.gain_heart();
                (text::MSG_GOT_HEART, 1)
            }
            _ => {
                self.hud.gems = self.hud.gems.saturating_add(20);
                (text::MSG_GOT_GEMS, 3)
            }
        };
        // ITEM frames: 0 key, 1 heart container, 2 grapple; 3 = gem (PICKUP).
        self.show_item = frame + 1;
        let jingle = match t.a {
            things::contents::GRAPPLE | things::contents::HEART => game_data::audio::sfx::ITEM,
            _ => game_data::audio::sfx::CHEST,
        };
        self.sfx(jingle);
        Mode::Dialogue(Dialogue::new(msg))
    }

    /// A heart container: one more heart, fully healed.
    pub(crate) fn gain_heart(&mut self) {
        self.hud.max_health = self.hud.max_health.saturating_add(2).min(20);
        self.hud.health = self.hud.max_health;
    }

    /// Fire the grapple if it's on a button that was just pressed.
    pub(crate) fn try_fire_hook(&mut self) -> bool {
        let button = match () {
            () if self.inventory.a == Item::Grapple => Buttons::A,
            () if self.inventory.b == Item::Grapple => Buttons::B,
            () => return false,
        };
        if self.hook.phase != 0 || self.player.swing != 0 || !self.input.pressed.contains(button) {
            return false;
        }
        self.hook =
            Hook { phase: 1, dist: 8, dir: self.player.facing, origin: self.player.centre() };
        true
    }

    /// Advance the grapple. Returns true while it keeps the player busy.
    pub(crate) fn tick_hook(&mut self) -> bool {
        match self.hook.phase {
            1 => {
                self.hook.dist += HOOK_SPEED;
                let (tx, ty) = self.hook.tip();
                let f = self.room.flags_at(tx >> 4, ty >> 4).0;
                // Enemies: a hit, and the hook comes back.
                let mut hit = false;
                for e in &mut self.entities.slots {
                    let (x, y, w, h) = e.hitbox();
                    if e.kind.is_enemy() && (x..x + w).contains(&tx) && (y..y + h).contains(&ty) {
                        e.take_hit(1, self.hook.dir);
                        hit = true;
                    }
                }
                if f & TILE_HOOK != 0 {
                    self.hook.phase = 3;
                } else if hit || f & TILE_SOLID != 0 || self.hook.dist >= HOOK_RANGE {
                    self.hook.phase = 2;
                }
                true
            }
            2 => {
                self.hook.dist -= HOOK_RETURN_SPEED;
                if self.hook.dist <= 8 {
                    self.hook.phase = 0;
                }
                true
            }
            3 => {
                // Pull the player along until something stops them (the
                // brazier itself). Pits don't matter while flying.
                let (moved, _) = {
                    let before = (self.player.x, self.player.y);
                    let room = &self.room;
                    self.player.push(room, self.hook.dir, ZIP_SPEED);
                    (before != (self.player.x, self.player.y), ())
                };
                let (cx, cy) = self.player.centre();
                let (vx, vy) = self.hook.dir.vector();
                let (hx, hy) = self.hook.tip();
                self.hook.dist = (hx - cx) * vx + (hy - cy) * vy;
                self.hook.origin = (cx, cy);
                if !moved {
                    self.hook.phase = 0;
                    // Landed: this is now the spot to come back to after a fall.
                    self.room_entry = (self.player.x, self.player.y, self.player.facing);
                }
                true
            }
            _ => false,
        }
    }
}
