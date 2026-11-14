//! Enemies, projectiles, pickups and effects: everything that isn't the
//! player. They live in a fixed array of `MAX_ENTITIES` slots (§3.5), are
//! spawned from the room's map objects when the room loads, and are cleared
//! when the player leaves.

use crate::fx::Fx;
use crate::player::{AnimState, Dir};
use crate::rng::Rng;
use crate::world::Collide;
use game_data::sprites::{self, anim};

/// Entity slots per room.
pub const MAX_ENTITIES: usize = 32;

/// What an entity is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Kind {
    /// Empty slot.
    #[default]
    None,
    /// Wanders randomly.
    Slime,
    /// Charges when the player lines up with it.
    Beast,
    /// Walks, stops, shoots rocks at the player.
    Octopus,
    /// The octopus's projectile.
    Rock,
    /// Pickup: restores one heart.
    Heart,
    /// Pickup: one gem.
    Gem,
    /// Defeat effect; spawns `drop` when it finishes.
    Puff,
    /// A villager: `timer` = text id, `state` = look (`things::npc::*`).
    Npc,
    /// A push block (state 1 = sliding one tile in `dir`).
    Block,
    /// Mini-boss: waits, then jumps at the player.
    Frog,
    /// Boss: walks towards the player and throws rocks in four directions.
    Cyclops,
    /// Heart container pickup (`flag` = taken).
    Container,
}

impl Kind {
    /// Can be hit by the sword and hurts on contact.
    pub const fn is_enemy(self) -> bool {
        matches!(self, Kind::Slime | Kind::Beast | Kind::Octopus | Kind::Frog | Kind::Cyclops)
    }

    /// Uses a 64×64 sprite.
    pub const fn is_big(self) -> bool {
        matches!(self, Kind::Frog | Kind::Cyclops)
    }

    const fn max_hp(self) -> i8 {
        match self {
            Kind::Slime | Kind::Octopus => 2,
            Kind::Beast => 3,
            Kind::Frog => 6,
            Kind::Cyclops => 10,
            _ => 1,
        }
    }

    /// Damage dealt to the player on contact, in half-hearts.
    pub const fn damage(self) -> u8 {
        match self {
            Kind::Beast | Kind::Frog | Kind::Cyclops => 2,
            Kind::Slime | Kind::Octopus | Kind::Rock => 1,
            _ => 0,
        }
    }

    /// Collision box relative to the sprite's top-left: (x, y, w, h).
    pub const fn hitbox(self) -> (i32, i32, i32, i32) {
        match self {
            Kind::Rock => (4, 4, 8, 8),
            Kind::Heart | Kind::Gem => (3, 3, 10, 10),
            Kind::Puff => (0, 0, 0, 0),
            Kind::Npc | Kind::Block => (0, 0, 16, 16),
            Kind::Container => (3, 3, 10, 10),
            // The frog's and cyclops's bodies inside their 64×64 frames.
            Kind::Frog => (16, 32, 32, 28),
            Kind::Cyclops => (12, 24, 40, 38),
            _ => (2, 3, 12, 12),
        }
    }
}

/// Ticks an enemy flashes (and can't be hurt again) after a hit.
pub const ENEMY_HURT_TICKS: u8 = 20;
/// Ticks a pickup stays before vanishing (it blinks for the last 2 s).
pub const PICKUP_LIFETIME: u16 = 480;
const SLIME_SPEED: Fx = Fx::from_raw(128); // 0.5 px/tick
const WALK_SPEED: Fx = Fx::from_raw(160); // 0.625 px/tick
const CHARGE_SPEED: Fx = Fx::from_raw(640); // 2.5 px/tick
const ROCK_SPEED: Fx = Fx::from_raw(448); // 1.75 px/tick
const KNOCKBACK_SPEED: Fx = Fx::from_raw(768); // 3 px/tick
const FROG_SPEED: Fx = Fx::from_raw(320); // 1.25 px/tick per axis
const BOSS_SPEED: Fx = Fx::from_raw(128); // 0.5 px/tick
/// Length of the frog's jump.
const FROG_JUMP_TICKS: i32 = 32;

/// One entity slot. `Copy`, so update code can take a copy, change it and
/// write it back without fighting the borrow checker.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Entity {
    /// What it is (`None` = free slot).
    pub kind: Kind,
    /// Sprite top-left, room pixels.
    pub x: Fx,
    /// Sprite top-left, room pixels.
    pub y: Fx,
    /// Facing / travel direction.
    pub dir: Dir,
    /// Hit points (enemies).
    pub hp: i8,
    /// AI timer (meaning depends on kind and state).
    pub timer: u16,
    /// AI state.
    pub state: u8,
    /// Hurt flash / invulnerability ticks left.
    pub hurt: u8,
    /// Knockback ticks left (moves along `kb_dir`).
    pub kb: u8,
    /// Knockback direction.
    pub kb_dir: Dir,
    /// What a `Puff` turns into when it finishes.
    pub drop: Kind,
    /// Persistence flag (bosses: defeated; container: taken). 0xffff = none.
    pub flag: u16,
    /// Animation.
    pub anim: AnimState,
}

/// What the room looks like to entity AI this tick.
pub struct Ctx<'a, C: Collide> {
    /// Room collision (edges are solid for entities).
    pub room: &'a C,
    /// Player hitbox centre, room pixels.
    pub player: (i32, i32),
    /// Deterministic randomness.
    pub rng: &'a mut Rng,
}

/// Something an entity asks the game to do this tick.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Nothing.
    None,
    /// Spawn a new entity.
    Spawn(Entity),
    /// Spawn four copies of this rock, one flying in each direction.
    Burst(Entity),
}

impl Entity {
    /// A fresh entity of `kind` at sprite position (x, y).
    pub fn new(kind: Kind, x: i32, y: i32) -> Entity {
        let anim_id = match kind {
            Kind::Slime => anim::SLIME_MOVE,
            Kind::Beast => anim::BEAST_WALK_DOWN,
            Kind::Octopus => anim::OCTOPUS_WALK_DOWN,
            Kind::Rock => anim::ROCK_SPIN,
            Kind::Puff => anim::PUFF_POOF,
            Kind::Frog => anim::FROG_IDLE,
            Kind::Cyclops => anim::CYCLOPS_WALK,
            _ => 0,
        };
        Entity {
            kind,
            x: Fx::from_int(x),
            y: Fx::from_int(y),
            hp: kind.max_hp(),
            timer: if matches!(kind, Kind::Heart | Kind::Gem) { PICKUP_LIFETIME } else { 0 },
            anim: AnimState::new(anim_id),
            flag: 0xffff,
            ..Entity::default()
        }
    }

    /// Hitbox in room pixels: (x, y, w, h).
    pub fn hitbox(&self) -> (i32, i32, i32, i32) {
        let (hx, hy, w, h) = self.kind.hitbox();
        (self.x.floor() + hx, self.y.floor() + hy, w, h)
    }

    /// Centre of the hitbox.
    pub fn centre(&self) -> (i32, i32) {
        let (x, y, w, h) = self.hitbox();
        (x + (w >> 1), y + (h >> 1))
    }

    /// Sprite sheet and frame to draw, or `None` for a blink-off frame.
    pub fn sprite(&self) -> Option<(u16, u8)> {
        // A quick flicker right after a hit (not the whole hurt time, or a
        // boss under attack would be invisible half the fight).
        if self.hurt > ENEMY_HURT_TICKS - 12 && self.hurt & 2 != 0 {
            return None;
        }
        if matches!(self.kind, Kind::Heart | Kind::Gem) && self.timer < 120 && self.timer & 8 != 0 {
            return None; // about to vanish
        }
        let sheet = match self.kind {
            Kind::None => return None,
            Kind::Slime => sprites::SLIME,
            Kind::Beast => sprites::BEAST,
            Kind::Octopus => sprites::OCTOPUS,
            Kind::Rock => sprites::ROCK,
            Kind::Heart | Kind::Gem => sprites::PICKUP,
            Kind::Puff => sprites::PUFF,
            Kind::Block => sprites::BLOCK,
            Kind::Frog => sprites::FROG,
            Kind::Cyclops => sprites::CYCLOPS,
            Kind::Container => sprites::ITEM,
            Kind::Npc => match u16::from(self.state) {
                game_data::things::npc::WOMAN => sprites::WOMAN,
                game_data::things::npc::VILLAGER => sprites::VILLAGER,
                _ => sprites::OLDMAN,
            },
        };
        let frame = match self.kind {
            Kind::Heart => 0,
            Kind::Gem => 1,
            Kind::Npc => self.dir as u8,
            Kind::Block => 0,
            Kind::Container => 1,
            _ => self.anim.frame(),
        };
        Some((sheet, frame))
    }

    /// Hit by the player's sword (or anything else) from direction `from`.
    /// Returns true if it took damage.
    pub fn take_hit(&mut self, damage: i8, push: Dir) -> bool {
        if !self.kind.is_enemy() || self.hurt > 0 || self.airborne() {
            return false;
        }
        self.hp = self.hp.saturating_sub(damage);
        self.hurt = ENEMY_HURT_TICKS;
        // Bosses are too heavy to push far.
        self.kb = if self.kind.is_big() { 3 } else { 8 };
        self.kb_dir = push;
        true
    }

    /// The frog mid-jump: can't be hit.
    pub fn airborne(&self) -> bool {
        self.kind == Kind::Frog && self.state == 1
    }

    /// How far above its shadow to draw it (the frog's jump arc).
    pub fn lift(&self) -> i32 {
        if self.airborne() {
            let t = i32::from(self.timer);
            (t * (FROG_JUMP_TICKS - t)) >> 3
        } else {
            0
        }
    }

    /// Move by (dx, dy) one pixel step at a time, stopping at walls.
    /// Returns true if blocked.
    fn walk<C: Collide>(&mut self, room: &C, dir: Dir, speed: Fx) -> bool {
        let (vx, vy) = dir.vector();
        let (hx, hy, w, h) = self.kind.hitbox();
        let mut blocked = false;
        for (axis, v) in [(0, vx), (1, vy)] {
            if v == 0 {
                continue;
            }
            let pos = if axis == 0 { self.x } else { self.y };
            let target = if v > 0 { pos + speed } else { pos - speed };
            let (mut p, end) = (pos.floor(), target.floor());
            let hits = |p: i32, e: &Entity| {
                let (x, y) = if axis == 0 { (p, e.y.floor()) } else { (e.x.floor(), p) };
                room.rect_hits_solid(x + hx, y + hy, w, h)
            };
            let mut stopped = false;
            while p != end {
                if hits(p + v, self) {
                    stopped = true;
                    break;
                }
                p += v;
            }
            if p == end && end == pos.floor() && hits(p + v, self) {
                stopped = true;
            }
            let new = if stopped { Fx::from_int(p) } else { target };
            if axis == 0 {
                self.x = new;
            } else {
                self.y = new;
            }
            blocked |= stopped;
        }
        blocked
    }

    /// Advance one tick. Returns false when the entity should be removed.
    pub fn update<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) -> (bool, Effect) {
        self.hurt = self.hurt.saturating_sub(1);
        if self.kb > 0 {
            self.kb -= 1;
            self.walk(ctx.room, self.kb_dir, KNOCKBACK_SPEED);
            if self.kb == 0 && self.hp <= 0 {
                return (false, Effect::Spawn(self.defeat(ctx.rng)));
            }
            return (true, Effect::None);
        }
        let mut effect = Effect::None;
        match self.kind {
            Kind::None => return (false, Effect::None),
            Kind::Slime => self.update_slime(ctx),
            Kind::Beast => self.update_beast(ctx),
            Kind::Octopus => effect = self.update_octopus(ctx),
            Kind::Rock => {
                if self.walk(ctx.room, self.dir, ROCK_SPEED) {
                    return (false, Effect::None);
                }
            }
            Kind::Npc | Kind::Container => return (true, Effect::None),
            Kind::Block => {
                if self.state == 1 {
                    let (vx, vy) = self.dir.vector();
                    self.x += Fx::from_int(vx);
                    self.y += Fx::from_int(vy);
                    self.timer = self.timer.saturating_sub(1);
                    if self.timer == 0 {
                        self.state = 0;
                    }
                }
                return (true, Effect::None);
            }
            Kind::Frog => self.update_frog(ctx),
            Kind::Cyclops => effect = self.update_cyclops(ctx),
            Kind::Heart | Kind::Gem => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    return (false, Effect::None);
                }
            }
            Kind::Puff => {
                self.timer += 1;
                if self.timer >= 24 {
                    if self.drop == Kind::None {
                        return (false, Effect::None);
                    }
                    // The puff becomes its drop, centred on the same spot.
                    *self = Entity::new(self.drop, self.x.floor() + 8, self.y.floor() + 8);
                    return (true, Effect::None);
                }
            }
        }
        self.anim.advance();
        (true, effect)
    }

    /// Replace a defeated enemy with a puff that may leave a drop.
    fn defeat(&self, rng: &mut Rng) -> Entity {
        let (cx, cy) = self.centre();
        let mut puff = Entity::new(Kind::Puff, cx - 16, cy - 16);
        if self.kind.is_big() {
            return puff; // the game handles boss rewards
        }
        puff.drop = match rng.below(4) {
            0 => Kind::Heart,
            1 | 2 => Kind::Gem,
            _ => Kind::None,
        };
        puff
    }

    fn random_dir(rng: &mut Rng) -> Dir {
        Dir::from_u8(rng.below(4) as u8)
    }

    /// Direction towards the player along the larger axis.
    fn towards(&self, player: (i32, i32)) -> Dir {
        let (cx, cy) = self.centre();
        let (dx, dy) = (player.0 - cx, player.1 - cy);
        if dx.abs() > dy.abs() {
            if dx > 0 { Dir::Right } else { Dir::Left }
        } else if dy > 0 {
            Dir::Down
        } else {
            Dir::Up
        }
    }

    fn walk_anim(&mut self, ids: [u16; 4]) {
        let want = ids[self.dir as usize];
        if self.anim.id != want {
            self.anim.id = want;
        }
    }

    /// State 0 = walk in `dir` for `timer` ticks; on 0 or a wall, pick again
    /// (sometimes standing still).
    fn update_slime<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) {
        if self.timer == 0 {
            self.state = u8::from(ctx.rng.below(4) != 0); // 1 = moving
            self.dir = Self::random_dir(ctx.rng);
            self.timer = 32 + ctx.rng.below(64) as u16;
        }
        self.timer -= 1;
        if self.state == 1 && self.walk(ctx.room, self.dir, SLIME_SPEED) {
            self.timer = 0;
        }
    }

    /// 0 walk, 1 wind-up (facing the player), 2 charge, 3 rest.
    fn update_beast<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) {
        const IDS: [u16; 4] = [
            anim::BEAST_WALK_DOWN,
            anim::BEAST_WALK_UP,
            anim::BEAST_WALK_LEFT,
            anim::BEAST_WALK_RIGHT,
        ];
        let (cx, cy) = self.centre();
        match self.state {
            0 => {
                if self.timer == 0 {
                    self.dir = Self::random_dir(ctx.rng);
                    self.timer = 40 + ctx.rng.below(60) as u16;
                }
                self.timer -= 1;
                if self.walk(ctx.room, self.dir, WALK_SPEED) {
                    self.timer = 0;
                }
                let lined_up = (ctx.player.0 - cx).abs() < 8 || (ctx.player.1 - cy).abs() < 8;
                if lined_up {
                    self.dir = self.towards(ctx.player);
                    (self.state, self.timer) = (1, 20);
                }
            }
            1 => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    (self.state, self.timer) = (2, 90);
                }
            }
            2 => {
                self.timer = self.timer.saturating_sub(1);
                if self.walk(ctx.room, self.dir, CHARGE_SPEED) || self.timer == 0 {
                    (self.state, self.timer) = (3, 45);
                }
            }
            _ => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.state = 0;
                }
            }
        }
        self.walk_anim(IDS);
    }

    /// 0 sit (vulnerable), 1 jump towards the player (airborne), repeat.
    fn update_frog<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) {
        match self.state {
            0 => {
                self.timer += 1;
                if self.timer >= 50 {
                    self.dir = self.towards(ctx.player);
                    (self.state, self.timer) = (1, 0);
                }
            }
            _ => {
                self.timer += 1;
                // Hop diagonally: towards the player on both axes.
                let (cx, cy) = self.centre();
                for (d, delta) in [(Dir::Right, ctx.player.0 - cx), (Dir::Down, ctx.player.1 - cy)]
                {
                    if delta.abs() > 2 {
                        let dir = if delta > 0 { d } else { d.opposite() };
                        self.walk(ctx.room, dir, FROG_SPEED);
                    }
                }
                if self.timer >= FROG_JUMP_TICKS as u16 {
                    (self.state, self.timer) = (0, 0);
                }
            }
        }
    }

    /// 0 walk towards the player, 1 stop and throw rocks in 4 directions.
    fn update_cyclops<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) -> Effect {
        self.timer += 1;
        match self.state {
            0 => {
                let dir = self.towards(ctx.player);
                self.walk(ctx.room, dir, BOSS_SPEED);
                if self.timer >= 100 {
                    (self.state, self.timer) = (1, 0);
                }
                Effect::None
            }
            _ => {
                if self.timer >= 30 {
                    (self.state, self.timer) = (0, 0);
                    let (cx, cy) = self.centre();
                    return Effect::Burst(Entity::new(Kind::Rock, cx - 8, cy - 8));
                }
                Effect::None
            }
        }
    }

    /// 0 walk, 1 aim (face the player), then shoot a rock and go back to 0.
    fn update_octopus<C: Collide>(&mut self, ctx: &mut Ctx<'_, C>) -> Effect {
        const IDS: [u16; 4] = [
            anim::OCTOPUS_WALK_DOWN,
            anim::OCTOPUS_WALK_UP,
            anim::OCTOPUS_WALK_LEFT,
            anim::OCTOPUS_WALK_RIGHT,
        ];
        let mut effect = Effect::None;
        match self.state {
            0 => {
                if self.timer == 0 {
                    self.dir = Self::random_dir(ctx.rng);
                    self.timer = 48 + ctx.rng.below(64) as u16;
                    if ctx.rng.below(2) == 0 {
                        (self.state, self.timer) = (1, 24);
                    }
                }
                self.timer = self.timer.saturating_sub(1);
                if self.state == 0 && self.walk(ctx.room, self.dir, WALK_SPEED) {
                    self.timer = 0;
                }
            }
            _ => {
                self.dir = self.towards(ctx.player);
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    let (vx, vy) = self.dir.vector();
                    let mut rock =
                        Entity::new(Kind::Rock, self.x.floor() + vx * 10, self.y.floor() + vy * 10);
                    rock.dir = self.dir;
                    effect = Effect::Spawn(rock);
                    self.state = 0;
                }
            }
        }
        self.walk_anim(IDS);
        effect
    }
}

/// The fixed-size entity array.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Entities {
    /// All slots.
    pub slots: [Entity; MAX_ENTITIES],
}

impl Default for Entities {
    fn default() -> Self {
        Entities { slots: [Entity::default(); MAX_ENTITIES] }
    }
}

impl Entities {
    /// Remove everything.
    pub fn clear(&mut self) {
        self.slots = [Entity::default(); MAX_ENTITIES];
    }

    /// Put `e` in a free slot. Returns false (and drops it) if full.
    pub fn spawn(&mut self, e: Entity) -> bool {
        match self.slots.iter_mut().find(|s| s.kind == Kind::None) {
            Some(slot) => {
                *slot = e;
                true
            }
            None => false,
        }
    }

    /// Spawn what's placed in room `room` of `map`: NPCs and blocks always,
    /// enemies only if `enemies` is set. `defeated(flag)` says whether a
    /// boss was already beaten.
    pub fn spawn_from_map(
        &mut self,
        map: &game_data::MapData,
        room: u8,
        enemies: bool,
        defeated: impl Fn(u16) -> bool,
    ) {
        use game_data::things;
        for t in map.things.iter().filter(|t| t.room == room) {
            let kind = match (t.kind, t.a) {
                (things::ENEMY, _) if !enemies => continue,
                (things::ENEMY, things::enemy::FROG | things::enemy::CYCLOPS) if defeated(t.b) => {
                    continue;
                }
                (things::ENEMY, things::enemy::SLIME) => Kind::Slime,
                (things::ENEMY, things::enemy::BEAST) => Kind::Beast,
                (things::ENEMY, things::enemy::OCTOPUS) => Kind::Octopus,
                (things::ENEMY, things::enemy::FROG) => Kind::Frog,
                (things::ENEMY, things::enemy::CYCLOPS) => Kind::Cyclops,
                (things::NPC, _) => Kind::Npc,
                (things::BLOCK, _) => Kind::Block,
                _ => continue,
            };
            let mut e = Entity::new(kind, t.x.into(), t.y.into());
            match kind {
                Kind::Npc => {
                    e.timer = t.a;
                    e.state = t.b as u8;
                }
                Kind::Frog | Kind::Cyclops => e.flag = t.b,
                _ => {}
            }
            self.spawn(e);
        }
    }

    /// Number of living enemies.
    pub fn enemies(&self) -> usize {
        self.slots.iter().filter(|e| e.kind.is_enemy()).count()
    }
}
