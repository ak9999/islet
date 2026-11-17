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
#![forbid(unsafe_code)]
// Lints = compiler/clippy checks. `deny` turns them into hard errors.
#![deny(clippy::float_arithmetic)] // GBA has no FPU: use `Fx` instead.
#![deny(clippy::std_instead_of_core)]
#![deny(clippy::panic, clippy::unwrap_used, clippy::expect_used)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
#![warn(missing_docs)]

pub mod color;
mod combat;
pub mod dungeon;
pub mod entity;
pub mod fx;
pub mod hash;
pub mod input;
pub mod items;
pub mod modes;
pub mod player;
pub mod replay;
pub mod rng;
pub mod save;
pub mod ui;
pub mod view;
pub mod world;

pub use color::Rgb15;
pub use fx::Fx;
pub use input::{Buttons, Input};
pub use view::{AudioEvents, BgLayer, FrameView, HudState, SpriteCmd, SpriteId};

use entity::Entities;
use game_data::maps;
use player::{Dir, HITBOX, Player};
use rng::Rng;
use view::SpriteList;
use world::{Area, Room};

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

/// Room size in pixels.
const ROOM_PX_W: i32 = ROOM_W as i32 * METATILE as i32;
/// Room size in pixels.
const ROOM_PX_H: i32 = ROOM_H as i32 * METATILE as i32;
/// Fade length (ticks) on each side of a warp.
pub const FADE_TICKS: u8 = 16;
/// Horizontal scroll: 240 px in 2^6 = 64 ticks (3.75 px/tick).
const SCROLL_SHIFT_X: u8 = 6;
/// Vertical scroll: 144 px in 2^5 = 32 ticks (4.5 px/tick).
const SCROLL_SHIFT_Y: u8 = 5;

/// A room-to-room scroll in progress. Tick counts are powers of two so the
/// per-tick interpolation is a multiply and a shift, never a divide.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Scroll {
    /// Direction: exactly one of `dx`/`dy` is ±1.
    pub dx: i8,
    /// Direction: exactly one of `dx`/`dy` is ±1.
    pub dy: i8,
    /// Ticks elapsed.
    pub t: u8,
    shift: u8,
    /// Player position at the start, in new-room coordinates.
    from: (Fx, Fx),
    /// Player position at the end (just inside the new room).
    to: (Fx, Fx),
}

impl Scroll {
    const fn frames(&self) -> u8 {
        1 << self.shift
    }

    /// Pixels the camera has moved so far.
    fn offset(&self) -> i32 {
        let dist = if self.dx != 0 { ROOM_PX_W } else { ROOM_PX_H };
        (dist * i32::from(self.t)) >> self.shift
    }
}

/// What the game is doing.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mode {
    /// Normal play.
    Play,
    /// Scrolling to the neighbouring room.
    Scroll(Scroll),
    /// Fading out before warping to `map`/`spawn`.
    FadeOut {
        /// Ticks elapsed.
        t: u8,
        /// Target map.
        map: u8,
        /// Target spawn.
        spawn: u8,
    },
    /// Fading in after a warp.
    FadeIn {
        /// Ticks elapsed.
        t: u8,
    },
    /// Out of hearts: a short spin, then the game over screen.
    Dying {
        /// Ticks elapsed.
        t: u8,
    },
    /// Game over: press START to continue from the last spawn.
    GameOver {
        /// Ticks elapsed.
        t: u8,
    },
    /// Title screen (only for games made with `Game::new_title`).
    Title {
        /// Ticks shown.
        t: u16,
    },
    /// A dialogue box is open.
    Dialogue(modes::Dialogue),
    /// The pause / inventory menu is open.
    Pause {
        /// Selected item row.
        cursor: u8,
    },
    /// Fell into a pit.
    Falling {
        /// Ticks elapsed.
        t: u8,
    },
    /// The credits roll (from the title, or once after beating the boss).
    Credits {
        /// Ticks elapsed.
        t: u16,
        /// Go back to the title afterwards (else back to play).
        from_title: bool,
    },
}

/// The entire game state. Everything lives inline (fixed size, no heap), so
/// the GBA can keep it in work RAM.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Game {
    frame: u32,
    rng: Rng,
    input: Input,
    mode: Mode,
    /// Current map (`game_data::maps::*`) and room within it.
    map: u8,
    rx: u8,
    ry: u8,
    room: Room,
    /// The room being scrolled away from (only drawn during a scroll).
    prev_room: Room,
    /// Was the player standing on a warp last tick? Warps fire on entry only.
    on_warp: bool,
    player: Player,
    hud: HudState,
    /// Enemies, projectiles, pickups and effects in the current room.
    entities: Entities,
    /// Where to come back after dying: the last spawn used (map, spawn).
    respawn: (u8, u8),
    /// No enemies spawn (used by the M3 tour test, `#! peaceful`).
    peaceful: bool,
    /// Owned items and what's on A/B.
    inventory: items::Inventory,
    /// HUD and menus, rebuilt every tick.
    ui: ui::UiLayer,
    /// Persistence flags (opened chests, unlocked doors, beaten bosses).
    flags: [u8; dungeon::FLAG_BYTES],
    /// Small keys held.
    keys: u8,
    /// Ticks spent pushing against something (doors, blocks).
    push_ticks: u8,
    /// Item shown above the player's head during a chest message (frame + 1).
    show_item: u8,
    /// Where the player entered the current room (pit respawn).
    room_entry: (Fx, Fx, Dir),
    /// The grapple.
    hook: dungeon::Hook,
    /// Sound effects requested since the last `drain_audio` (bit mask).
    /// Output only: not part of the state hash.
    sfx: u32,
    /// The frontend should store a save now (`take_save_request`).
    save_request: bool,
    /// Title screen: a valid save to continue from, if any.
    continue_from: Option<save::SaveData>,
    /// Title screen: the stored save was damaged (shown as a warning).
    save_corrupt: bool,
    /// Pause menu: the game was just saved (shows "SAVED").
    saved_in_pause: bool,
    /// Rebuilt at the end of every tick; `frame()` hands out a view of it.
    sprites: SpriteList,
}

/// Upper bound for `size_of::<Game>()` (PLAN.md §3.8).
pub const GAME_SIZE_BUDGET: usize = 24 * 1024;
// Fails compilation if `Game` ever grows past the budget.
const _: () = assert!(core::mem::size_of::<Game>() < GAME_SIZE_BUDGET);

impl Game {
    /// Create a new game at the manifest's start spawn. `seed` comes from the
    /// frontend (e.g. the clock on desktop); the core never reads time or OS
    /// randomness.
    pub fn new(seed: u32) -> Self {
        Self::new_at(seed, maps::START_MAP, maps::START_SPAWN)
    }

    /// Create a new game at a specific map and spawn (tests, replays).
    pub fn new_at(seed: u32, map: u8, spawn: u8) -> Self {
        let empty = Room::from_ascii(&[b"..............."; ROOM_H as usize]);
        let mut g = Game {
            frame: 0,
            rng: Rng::new(seed),
            input: Input::default(),
            mode: Mode::Play,
            map: 0,
            rx: 0,
            ry: 0,
            room: empty.clone(),
            prev_room: empty,
            on_warp: false,
            player: Player::new(0, 0),
            hud: HudState { health: 6, max_health: 6, gems: 0 },
            entities: Entities::default(),
            respawn: (map, spawn),
            peaceful: false,
            inventory: items::Inventory::default(),
            ui: ui::UiLayer::default(),
            flags: [0; dungeon::FLAG_BYTES],
            keys: 0,
            push_ticks: 0,
            show_item: 0,
            room_entry: (Fx::ZERO, Fx::ZERO, Dir::Down),
            hook: dungeon::Hook::default(),
            sfx: 0,
            save_request: false,
            continue_from: None,
            save_corrupt: false,
            saved_in_pause: false,
            sprites: SpriteList::new(),
        };
        g.enter_spawn(map, spawn);
        g.build_sprites();
        g.build_ui();
        g
    }

    /// A new game that begins on the title screen (what the real frontends
    /// use; tests and replays start straight in play with `Game::new`).
    pub fn new_title(seed: u32) -> Self {
        Self::new_title_with_save(seed, None)
    }

    /// The title screen, with the stored save (if the frontend found one).
    /// START continues from a valid save; a damaged one is reported on the
    /// title and a new game starts instead.
    pub fn new_title_with_save(seed: u32, stored: Option<&[u8]>) -> Self {
        let mut g = Self::new(seed);
        g.mode = Mode::Title { t: 0 };
        match stored.map(save::SaveData::read) {
            Some(Ok(d)) => g.continue_from = Some(d),
            Some(Err(_)) => g.save_corrupt = true,
            None => {}
        }
        g.build_sprites();
        g.build_ui();
        g
    }

    /// Encode the game into a save blob (PLAN.md §6). The player will
    /// continue from their last entrance.
    pub fn save(&self, out: &mut [u8; save::SAVE_SIZE]) {
        save::SaveData {
            map: self.respawn.0,
            spawn: self.respawn.1,
            health: self.hud.health.max(2),
            max_health: self.hud.max_health,
            gems: self.hud.gems,
            keys: self.keys,
            inventory: self.inventory,
            flags: self.flags,
            rng: self.rng.state(),
        }
        .write(out);
    }

    /// Restore a save into this game and continue from its entrance.
    pub fn load(&mut self, data: &[u8]) -> Result<(), save::SaveError> {
        let d = save::SaveData::read(data)?;
        self.apply_save(&d);
        self.enter_spawn(d.map, d.spawn);
        self.mode = Mode::FadeIn { t: 0 };
        self.build_sprites();
        self.build_ui();
        Ok(())
    }

    pub(crate) fn apply_save(&mut self, d: &save::SaveData) {
        self.hud.health = d.health;
        self.hud.max_health = d.max_health;
        self.hud.gems = d.gems;
        self.keys = d.keys;
        self.inventory = d.inventory;
        self.flags = d.flags;
        self.rng = Rng::new(d.rng);
        self.respawn = (d.map, d.spawn);
    }

    /// True once after the game wants to be saved (after each warp, or
    /// SELECT in the pause menu). The frontend then calls `save` and stores
    /// the bytes.
    pub fn take_save_request(&mut self) -> bool {
        core::mem::take(&mut self.save_request)
    }

    /// Advance the simulation by exactly one 1/60 s frame, given the buttons
    /// held during this frame.
    pub fn tick(&mut self, buttons: Buttons) {
        // `wrapping_add` makes overflow explicit and panic-free (§3.11).
        self.frame = self.frame.wrapping_add(1);
        self.input.update(buttons);
        self.mode = match self.mode {
            Mode::Play => self.tick_play(),
            Mode::Scroll(s) => self.tick_scroll(s),
            Mode::FadeOut { t, map, spawn } if t + 1 >= FADE_TICKS => {
                self.enter_spawn(map, spawn);
                // Autosave at every entrance (warps, continues, new games).
                self.save_request = true;
                // Leaving the ruin with the boss beaten: the credits roll, once.
                if self.map == maps::OVERWORLD
                    && self.boss_beaten()
                    && !self.flag(modes::CREDITS_FLAG)
                {
                    self.set_flag(modes::CREDITS_FLAG);
                    Mode::Credits { t: 0, from_title: false }
                } else {
                    Mode::FadeIn { t: 0 }
                }
            }
            Mode::FadeOut { t, map, spawn } => Mode::FadeOut { t: t + 1, map, spawn },
            Mode::FadeIn { t } if t + 1 >= FADE_TICKS => Mode::Play,
            Mode::FadeIn { t } => Mode::FadeIn { t: t + 1 },
            Mode::Dying { t } if t + 1 >= combat::DYING_TICKS => {
                self.sfx(game_data::audio::sfx::GAME_OVER);
                Mode::GameOver { t: 0 }
            }
            Mode::Dying { t } => {
                // Spin around while falling over.
                self.player.facing = Dir::from_u8([0, 3, 1, 2][usize::from((t >> 3) & 3)]);
                Mode::Dying { t: t + 1 }
            }
            Mode::GameOver { t } => self.tick_game_over(t),
            Mode::Title { t } => self.tick_title(t),
            Mode::Dialogue(d) => self.tick_dialogue(d),
            Mode::Pause { cursor } => self.tick_pause(cursor),
            Mode::Falling { t } => self.tick_falling(t),
            Mode::Credits { t, from_title } => self.tick_credits(t, from_title),
        };
        self.build_sprites();
        self.build_ui();
    }

    fn map_data(&self) -> Option<&'static game_data::MapData> {
        maps::MAPS.get(usize::from(self.map))
    }

    fn room_index(&self) -> u8 {
        let w = self.map_data().map_or(1, |m| m.rooms_w);
        self.ry.wrapping_mul(w).wrapping_add(self.rx)
    }

    fn load_room(&mut self) {
        if let Some(r) = self.map_data().and_then(|m| m.room(self.rx.into(), self.ry.into())) {
            self.room = Room::from_data(r);
        }
    }

    /// Put the player at a spawn point (game start, after a warp).
    fn enter_spawn(&mut self, map: u8, spawn: u8) {
        let Some(md) = maps::MAPS.get(usize::from(map)) else { return };
        let Some(sp) = md.spawns.get(usize::from(spawn)) else { return };
        self.map = map;
        // A division, but only once per warp, not per frame.
        let w = md.rooms_w.max(1);
        (self.rx, self.ry) = (sp.room % w, sp.room / w);
        self.load_room();
        self.player = Player::new_facing(sp.x.into(), sp.y.into(), Dir::from_u8(sp.facing));
        self.on_warp = self.warp_under_player().is_some();
        self.respawn = (map, spawn);
        self.room_entry = (self.player.x, self.player.y, self.player.facing);
        self.hook = dungeon::Hook::default();
        self.spawn_room_entities();
    }

    /// Clear the entity list and spawn the current room's enemies, as in
    /// Link's Awakening (enemies come back each time you enter a room).
    fn spawn_room_entities(&mut self) {
        self.entities.clear();
        let room = self.room_index();
        let flags = self.flags;
        let defeated =
            |f: u16| flags.get(usize::from(f >> 3)).is_some_and(|b| b & (1 << (f & 7)) != 0);
        if let Some(md) = self.map_data() {
            self.entities.spawn_from_map(md, room, !self.peaceful, defeated);
        }
        // Villagers block their tile, like a wall.
        for e in self.entities.slots.iter().filter(|e| e.kind == entity::Kind::Npc) {
            let (tx, ty) = (e.x.floor() >> 4, e.y.floor() >> 4);
            let flags = self.room.flags_at(tx, ty);
            self.room.set(
                tx,
                ty,
                self.room.tile(tx, ty),
                world::TileFlags(flags.0 | world::TileFlags::SOLID.0),
            );
        }
        self.apply_room_state();
    }

    /// Turn enemies off (or back on, from the next room). For tests that are
    /// about exploring, not fighting. Villagers stay.
    pub fn set_peaceful(&mut self, peaceful: bool) {
        self.peaceful = peaceful;
        if peaceful {
            for e in &mut self.entities.slots {
                if e.kind != entity::Kind::Npc {
                    *e = entity::Entity::default();
                }
            }
        }
    }

    fn tick_play(&mut self) -> Mode {
        let Some(map) = self.map_data() else { return Mode::Play };
        if self.input.pressed.contains(Buttons::START) {
            self.sfx(game_data::audio::sfx::MENU_OPEN);
            self.saved_in_pause = false;
            return Mode::Pause { cursor: 0 };
        }
        if self.input.pressed.contains(Buttons::A) && self.player.swing == 0 && self.hook.phase == 0
        {
            if let Some(chest) = self.chest_in_front() {
                return self.open_chest(chest);
            }
            if let Some(text) = self.talk_target() {
                return Mode::Dialogue(modes::Dialogue::new(text));
            }
        }
        if self.hook.phase != 0 {
            self.tick_hook();
        } else if self.try_fire_hook() {
            self.sfx(game_data::audio::sfx::HOOK);
        } else {
            let area = Area {
                room: &self.room,
                map,
                rx: self.rx.into(),
                ry: self.ry.into(),
                flags: &self.flags,
            };
            self.player.update(&self.input, &area, self.inventory.a, self.inventory.b);
            if self.player.swing == 1 {
                self.sfx(game_data::audio::sfx::SWORD);
            }
        }
        if let Some(mode) = self.combat() {
            return mode;
        }
        if self.hook.phase == 0
            && let Some(mode) = self.dungeon_tick()
        {
            return mode;
        }
        if let Some(s) = self.start_scroll() {
            return Mode::Scroll(s);
        }
        let warp = self.warp_under_player();
        let was_on_warp = core::mem::replace(&mut self.on_warp, warp.is_some());
        match warp {
            Some(w) if !was_on_warp => Mode::FadeOut { t: 0, map: w.map, spawn: w.spawn },
            _ => Mode::Play,
        }
    }

    /// If the player's hitbox has left the room, switch to the neighbouring
    /// room and start scrolling. (Collision only lets the player off an edge
    /// where a neighbour exists.)
    fn start_scroll(&mut self) -> Option<Scroll> {
        let (x, y, w, h) = self.player.hitbox();
        let (dx, dy) = if x + w > ROOM_PX_W {
            (1, 0)
        } else if x < 0 {
            (-1, 0)
        } else if y + h > ROOM_PX_H {
            (0, 1)
        } else if y < 0 {
            (0, -1)
        } else {
            return None;
        };
        let (nx, ny) = (i32::from(self.rx) + dx, i32::from(self.ry) + dy);
        self.map_data()?.room(nx, ny)?;
        self.prev_room = self.room.clone();
        (self.rx, self.ry) = (nx as u8, ny as u8);
        self.load_room();
        // Enemies vanish during the scroll; the new room's appear after it.
        self.entities.clear();
        self.player.swing = 0;
        self.hook = dungeon::Hook::default();
        self.push_ticks = 0;

        // Same spot in new-room coordinates, then just inside the edge.
        let from = (
            self.player.x - Fx::from_int(dx * ROOM_PX_W),
            self.player.y - Fx::from_int(dy * ROOM_PX_H),
        );
        let to_x = match dx {
            1 => Fx::from_int(2 - HITBOX.x),
            -1 => Fx::from_int(ROOM_PX_W - 2 - HITBOX.x - HITBOX.w),
            _ => from.0,
        };
        let to_y = match dy {
            1 => Fx::from_int(2 - HITBOX.y),
            -1 => Fx::from_int(ROOM_PX_H - 2 - HITBOX.y - HITBOX.h),
            _ => from.1,
        };
        self.player.teleport(from.0, from.1);
        let shift = if dx != 0 { SCROLL_SHIFT_X } else { SCROLL_SHIFT_Y };
        Some(Scroll { dx: dx as i8, dy: dy as i8, t: 0, shift, from, to: (to_x, to_y) })
    }

    fn tick_scroll(&mut self, mut s: Scroll) -> Mode {
        s.t = s.t.saturating_add(1);
        let lerp = |a: Fx, b: Fx| {
            Fx::from_raw(a.raw() + (((b.raw() - a.raw()) * i32::from(s.t)) >> s.shift))
        };
        self.player.teleport(lerp(s.from.0, s.to.0), lerp(s.from.1, s.to.1));
        self.player.animate_walk();
        if s.t >= s.frames() {
            self.on_warp = self.warp_under_player().is_some();
            self.room_entry = (self.player.x, self.player.y, self.player.facing);
            self.spawn_room_entities();
            Mode::Play
        } else {
            Mode::Scroll(s)
        }
    }

    /// The warp whose rectangle contains the centre of the player's hitbox.
    fn warp_under_player(&self) -> Option<&'static game_data::Warp> {
        let map = self.map_data()?;
        let room = self.room_index();
        let (x, y, w, h) = self.player.hitbox();
        let (cx, cy) = (x + (w >> 1), y + (h >> 1));
        map.warps.iter().find(|wp| {
            let (wx, wy) = (i32::from(wp.x), i32::from(wp.y));
            wp.room == room
                && (wx..wx + i32::from(wp.w)).contains(&cx)
                && (wy..wy + i32::from(wp.h)).contains(&cy)
        })
    }

    /// Screen position of the current room's top-left corner.
    fn room_origin(&self) -> (i32, i32) {
        let base = (0, i32::from(HUD_H));
        match self.mode {
            Mode::Scroll(s) => {
                let rest_x = i32::from(s.dx) * (ROOM_PX_W - s.offset());
                let rest_y = i32::from(s.dy) * (ROOM_PX_H - s.offset());
                (base.0 + rest_x, base.1 + rest_y)
            }
            _ => base,
        }
    }

    /// Request a sound effect (`game_data::audio::sfx::*`).
    pub(crate) fn sfx(&mut self, id: u8) {
        self.sfx |= 1u32.checked_shl(u32::from(id)).unwrap_or(0);
    }

    /// Sounds to start (since the last call) and the music that should be
    /// playing. Frontends call this once per displayed frame.
    pub fn drain_audio(&mut self) -> AudioEvents {
        use game_data::audio::music;
        let boss = self.entities.slots.iter().any(|e| e.kind == entity::Kind::Cyclops);
        let track = match self.mode {
            Mode::Title { .. } => music::VILLAGE,
            Mode::GameOver { .. } | Mode::Dying { .. } => music::NONE,
            _ if boss => music::BOSS,
            _ => game_data::audio::MAP_MUSIC.get(usize::from(self.map)).copied().unwrap_or(0),
        };
        AudioEvents { sfx: core::mem::take(&mut self.sfx), music: track }
    }

    /// What to draw this frame.
    pub fn frame(&self) -> FrameView<'_> {
        let (ox, oy) = self.room_origin();
        let (mx, my) = (i16::from(self.rx) * ROOM_W as i16, i16::from(self.ry) * ROOM_H as i16);
        let current = BgLayer {
            tiles: self.room.tiles(),
            x: clamp_i16(ox),
            y: clamp_i16(oy),
            map_x: mx,
            map_y: my,
        };
        let bg_layers = match self.mode {
            Mode::Scroll(s) => {
                let (dx, dy) = (i32::from(s.dx), i32::from(s.dy));
                let prev = BgLayer {
                    tiles: self.prev_room.tiles(),
                    x: clamp_i16(ox - dx * ROOM_PX_W),
                    y: clamp_i16(oy - dy * ROOM_PX_H),
                    map_x: mx - i16::from(s.dx) * ROOM_W as i16,
                    map_y: my - i16::from(s.dy) * ROOM_H as i16,
                };
                [Some(prev), Some(current)]
            }
            _ => [Some(current), None],
        };
        let fade = match self.mode {
            Mode::FadeOut { t, .. } => t,
            Mode::FadeIn { t } => FADE_TICKS - t,
            Mode::Title { .. } => 6,
            Mode::GameOver { .. } => 10,
            _ => 0,
        };
        FrameView {
            bg_layers,
            sprites: self.sprites.as_slice(),
            hud: self.hud,
            fade,
            ui: &self.ui.cells,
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

    /// The entities in the current room (read-only).
    pub const fn entities(&self) -> &Entities {
        &self.entities
    }

    /// HUD values (health, gems).
    pub const fn hud(&self) -> HudState {
        self.hud
    }

    /// Small keys held.
    pub const fn keys_held(&self) -> u8 {
        self.keys
    }

    /// Items and A/B assignment.
    pub const fn inventory(&self) -> items::Inventory {
        self.inventory
    }

    /// The UI layer (HUD, menus) as last built.
    pub const fn ui(&self) -> &ui::UiLayer {
        &self.ui
    }

    /// What the game is doing (playing, scrolling, fading).
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Current map id and room coordinates.
    pub const fn location(&self) -> (u8, u8, u8) {
        (self.map, self.rx, self.ry)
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
        match self.mode {
            Mode::Play => h.u8(0),
            Mode::Scroll(s) => {
                h.u8(1);
                h.u8(s.dx as u8);
                h.u8(s.dy as u8);
                h.u8(s.t);
            }
            Mode::FadeOut { t, map, spawn } => {
                h.u8(2);
                h.u8(t);
                h.u8(map);
                h.u8(spawn);
            }
            Mode::FadeIn { t } => {
                h.u8(3);
                h.u8(t);
            }
            Mode::Dying { t } => {
                h.u8(4);
                h.u8(t);
            }
            Mode::GameOver { t } => {
                h.u8(5);
                h.u8(t);
            }
            Mode::Title { t } => {
                h.u8(6);
                h.u16(t);
            }
            Mode::Dialogue(d) => {
                h.u8(7);
                h.u16(d.text);
                h.u16(d.page);
                h.u8(d.shown);
                h.u8(d.t);
            }
            Mode::Pause { cursor } => {
                h.u8(8);
                h.u8(cursor);
            }
            Mode::Falling { t } => {
                h.u8(9);
                h.u8(t);
            }
            Mode::Credits { t, from_title } => {
                h.u8(10);
                h.u16(t);
                h.u8(u8::from(from_title));
            }
        }
        for b in self.flags {
            h.u8(b);
        }
        for v in [self.keys, self.push_ticks, self.show_item, self.hook.phase, self.hook.dir as u8]
        {
            h.u8(v);
        }
        h.i32(self.hook.dist);
        h.i32(self.hook.origin.0);
        h.i32(self.hook.origin.1);
        h.i32(self.room_entry.0.raw());
        h.i32(self.room_entry.1.raw());
        h.u8(self.room_entry.2 as u8);
        for e in &self.entities.slots {
            h.u16(e.flag);
        }
        h.u16(self.inventory.owned);
        h.u8(self.inventory.a as u8);
        h.u8(self.inventory.b as u8);
        h.u8(u8::from(self.peaceful));
        h.u8(self.respawn.0);
        h.u8(self.respawn.1);
        h.u16(self.hud.gems);
        let p = &self.player;
        for v in [p.swing, u8::from(p.shield), p.iframes, p.kb, p.kb_dir as u8] {
            h.u8(v);
        }
        for e in &self.entities.slots {
            h.u8(e.kind as u8);
            h.i32(e.x.raw());
            h.i32(e.y.raw());
            for v in [e.dir as u8, e.hp as u8, e.state, e.hurt, e.kb, e.kb_dir as u8, e.drop as u8]
            {
                h.u8(v);
            }
            h.u16(e.timer);
            h.u16(e.anim.id);
            h.u8(e.anim.step);
            h.u8(e.anim.ticks);
        }
        h.u8(self.map);
        h.u8(self.rx);
        h.u8(self.ry);
        h.u8(u8::from(self.on_warp));
        h.i32(self.player.x.raw());
        h.i32(self.player.y.raw());
        h.u8(self.player.facing as u8);
        let anim = self.player.anim();
        h.u16(anim.id);
        h.u8(anim.step);
        h.u8(anim.ticks);
        h.u8(self.hud.health);
        h.u8(self.hud.max_health);
        for (t, f) in self.room.tiles().iter().zip(self.room.flags()) {
            h.u8(t.0);
            h.u8(*f);
        }
        h.finish()
    }

    /// Rebuild the sprite list, sorted by the bottom edge so things lower on
    /// the screen are drawn in front (top-down depth).
    fn build_sprites(&mut self) {
        let (ox, oy) = self.room_origin();
        let mut list: [(i32, SpriteCmd); view::MAX_SPRITES] =
            [(0, SpriteCmd::default()); view::MAX_SPRITES];
        let mut n = 0;
        let mut add = |sheet: u16, frame: u8, x: i32, y: i32, h: i32| {
            if let Some(slot) = list.get_mut(n) {
                let cmd = SpriteCmd {
                    id: SpriteId(sheet),
                    frame,
                    x: clamp_i16(x + ox),
                    y: clamp_i16(y + oy),
                    flip_x: false,
                    priority: 1,
                    palette: 0,
                };
                *slot = (y + h, cmd);
                n += 1;
            }
        };
        let p = &self.player;
        let (px, py) = (p.x.floor(), p.y.floor());
        let falling_out = matches!(self.mode, Mode::Falling { t } if t >= dungeon::FALL_TICKS / 2);
        if p.visible() && !falling_out && !matches!(self.mode, Mode::Title { .. }) {
            add(SpriteId::PLAYER.0, p.anim().frame(), px, py, 16);
        }
        if self.show_item != 0 && matches!(self.mode, Mode::Dialogue(_)) {
            // Held up above the head while the chest message shows.
            let (sheet, frame) = match self.show_item - 1 {
                3 => (game_data::sprites::PICKUP, 1),
                f => (game_data::sprites::ITEM, f),
            };
            add(sheet, frame, px, py - 14, 32);
        }
        if self.hook.phase != 0 {
            let (tx, ty) = self.hook.tip();
            add(game_data::sprites::HOOK, [2, 0, 3, 1][self.hook.dir as usize], tx - 8, ty - 8, 16);
        }
        if let Some(sw) = p.sword() {
            add(game_data::sprites::SWORD, sw.frame, px + sw.dx, py + sw.dy, 16);
        }
        let scrolling = matches!(self.mode, Mode::Scroll(_));
        for e in self.entities.slots.iter().filter(|_| !scrolling) {
            if let Some((sheet, frame)) = e.sprite() {
                let size = match e.kind {
                    entity::Kind::Puff => 32,
                    k if k.is_big() => 64,
                    _ => 16,
                };
                // Blocks sit flat on the floor: sort them behind standing things.
                let depth = if e.kind == entity::Kind::Block { 0 } else { size };
                add(sheet, frame, e.x.floor(), e.y.floor() - e.lift(), depth + e.lift());
            }
        }
        // Insertion sort: at most 64 items, already nearly sorted each frame.
        let list = &mut list[..n];
        for i in 1..list.len() {
            let mut j = i;
            while j > 0 && list[j - 1].0 > list[j].0 {
                list.swap(j - 1, j);
                j -= 1;
            }
        }
        self.sprites.clear();
        for (_, cmd) in list.iter() {
            self.sprites.push(*cmd);
        }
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
        // The player plus the village's three villagers.
        assert_eq!(v.sprites.len(), 4);
        let player = v.sprites.iter().find(|s| s.id == SpriteId::PLAYER).unwrap();
        // The start spawn is in the village room (1,1), local (144, 80).
        assert_eq!(g.location(), (maps::OVERWORLD, 1, 1));
        assert_eq!((player.x, player.y), (144, 80 + 16));
    }

    #[test]
    fn credits_from_the_title() {
        let mut g = Game::new_title(1);
        g.tick(Buttons::B);
        assert!(matches!(g.mode(), Mode::Credits { from_title: true, .. }));
        let mut seen = false;
        for _ in 0..2000 {
            g.tick(Buttons::NONE);
            let mut row = [0u8; 30];
            for y in 0..20 {
                g.ui().row_text(y, &mut row);
                seen |= row.windows(9).any(|w| w == b"Pixel-boy");
            }
            if matches!(g.mode(), Mode::Title { .. }) {
                break;
            }
        }
        assert!(seen, "the art credit scrolls past");
        assert!(matches!(g.mode(), Mode::Title { .. }), "back to the title");
    }

    #[test]
    fn audio_events() {
        use game_data::audio::{music, sfx};
        let mut g = Game::new_at(1, maps::TESTROOM, 0);
        g.drain_audio();
        g.tick(Buttons::A);
        let a = g.drain_audio();
        assert!(a.sounds().any(|s| s == sfx::SWORD), "swinging plays the sword sound");
        assert_eq!(g.drain_audio().sfx, 0, "draining clears");
        assert_eq!(a.music, music::NONE, "the test room has no music");
        let mut g = Game::new(1);
        assert_eq!(g.drain_audio().music, music::VILLAGE);
        let mut g = Game::new_at(1, maps::DUNGEON, 0);
        assert_eq!(g.drain_audio().music, music::DUNGEON);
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
