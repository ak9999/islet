//! Combat and pickups (M5): runs the entities, then resolves sword hits,
//! enemy and projectile contact (with the shield), and collecting drops.
//! A child module of the crate root, so it can use `Game`'s private fields.

use crate::dungeon::NoPits;
use crate::entity::{Ctx, Effect, Entity, Kind, MAX_ENTITIES};
use crate::player::Dir;
use crate::{Game, Mode};

/// Death pause before respawning (ticks).
pub const DYING_TICKS: u8 = 90;
/// Sword damage per hit.
const SWORD_DAMAGE: i8 = 1;

fn overlaps(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

impl Game {
    /// Run entities and resolve every interaction for this tick. Returns a
    /// new mode if the player died.
    pub(crate) fn combat(&mut self) -> Option<Mode> {
        use game_data::audio::sfx;
        let mut sounds = 0u32;
        let mut play = |id: u8| sounds |= 1 << id;
        // 1. Entities think and move. Each is copied out, updated, written
        //    back; spawns (rocks, puffs) go into free slots.
        let mut defeated_boss = None;
        {
            let room = NoPits(&self.room);
            let mut ctx = Ctx { room: &room, player: self.player.centre(), rng: &mut self.rng };
            for i in 0..MAX_ENTITIES {
                let mut e = self.entities.slots[i];
                if e.kind == Kind::None {
                    continue;
                }
                let (keep, effect) = e.update(&mut ctx);
                self.entities.slots[i] = if keep { e } else { Entity::default() };
                if !keep && e.kind.is_big() {
                    defeated_boss = Some(e);
                }
                if !keep && e.kind.is_enemy() {
                    play(sfx::DEFEAT);
                }
                if matches!(effect, Effect::Burst(_))
                    || matches!(effect, Effect::Spawn(n) if keep && n.kind == Kind::Rock)
                {
                    play(sfx::SHOOT);
                }
                match effect {
                    Effect::None => {}
                    // A defeated enemy turns into its puff in the same slot.
                    Effect::Spawn(new) if !keep => self.entities.slots[i] = new,
                    Effect::Spawn(new) => {
                        self.entities.spawn(new);
                    }
                    Effect::Burst(rock) => {
                        for dir in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                            self.entities.spawn(Entity { dir, ..rock });
                        }
                    }
                }
            }
        }
        if let Some(boss) = defeated_boss {
            self.set_flag(boss.flag);
            if boss.kind == Kind::Cyclops {
                self.spawn_container(boss.flag + 1);
            }
        }

        // 2. The sword hits enemies (pushing them away) and breaks rocks.
        if let Some(pose) = self.player.sword() {
            let (px, py) = (self.player.x.floor(), self.player.y.floor());
            let hb = (px + pose.hitbox.0, py + pose.hitbox.1, pose.hitbox.2, pose.hitbox.3);
            let push = self.player.facing;
            for e in &mut self.entities.slots {
                if !overlaps(hb, e.hitbox()) {
                    continue;
                }
                if e.kind.is_enemy() {
                    if e.take_hit(SWORD_DAMAGE, push) {
                        play(sfx::HIT);
                    }
                } else if e.kind == Kind::Rock {
                    *e = Entity::default();
                }
            }
        }

        // 3. Touching enemies, rocks and pickups.
        let hurtbox = self.player.hurtbox();
        let mut container = None;
        for e in &mut self.entities.slots {
            if e.kind == Kind::None || !overlaps(hurtbox, e.hitbox()) {
                continue;
            }
            let from = e.centre();
            match e.kind {
                k if k.is_enemy() && e.hp > 0 && !e.airborne() => {
                    if self.player.blocks(from) {
                        // Shield bash: the enemy bounces off.
                        e.kb = 6;
                        e.kb_dir = Dir::towards(self.player.centre(), from);
                    } else if self.player.hurt(from) {
                        self.hud.health = self.hud.health.saturating_sub(k.damage());
                        play(sfx::HURT);
                    }
                }
                Kind::Rock => {
                    if self.player.blocks(from) {
                        play(sfx::BLOCK);
                    } else if self.player.hurt(from) {
                        self.hud.health = self.hud.health.saturating_sub(Kind::Rock.damage());
                        play(sfx::HURT);
                    }
                    *e = Entity::default();
                }
                Kind::Heart => {
                    play(sfx::HEAL);
                    self.hud.health = (self.hud.health + 2).min(self.hud.max_health);
                    *e = Entity::default();
                }
                Kind::Gem => {
                    play(sfx::PICKUP);
                    self.hud.gems = self.hud.gems.saturating_add(1);
                    *e = Entity::default();
                }
                Kind::Container => {
                    play(sfx::ITEM);
                    container = Some(e.flag);
                    *e = Entity::default();
                }
                _ => {}
            }
        }

        self.sfx |= sounds;
        // Applied after the loop: the loop borrows the entity list.
        if let Some(flag) = container {
            self.gain_heart();
            self.set_flag(flag);
        }

        (self.hud.health == 0).then_some(Mode::Dying { t: 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Buttons;
    use crate::entity::Kind;
    use game_data::maps;

    /// A game in the empty arena-like test room with only the given entity.
    fn arena_with(kind: Kind, x: i32, y: i32) -> Game {
        let mut g = Game::new_at(1, maps::TESTROOM, 0);
        g.entities.clear();
        g.entities.spawn(Entity::new(kind, x, y));
        g
    }

    fn run(g: &mut Game, b: Buttons, n: u32) {
        for _ in 0..n {
            g.tick(b);
        }
    }

    #[test]
    fn sword_damages_and_knocks_back() {
        // Player at (112, 64) facing down; slime just below.
        let mut g = arena_with(Kind::Slime, 112, 84);
        g.player.facing = Dir::Down;
        let y0 = g.entities.slots[0].y;
        g.tick(Buttons::A);
        run(&mut g, Buttons::NONE, 8);
        let e = g.entities.slots[0];
        assert_eq!(e.hp, 1, "one hit");
        assert!(e.y > y0, "pushed away (down)");
    }

    #[test]
    fn enemies_die_and_leave_a_puff() {
        let mut g = arena_with(Kind::Slime, 112, 84);
        g.player.facing = Dir::Down;
        for _ in 0..3 {
            g.tick(Buttons::A);
            run(&mut g, Buttons::NONE, 30);
            // walk back into range
            g.entities.slots.iter_mut().filter(|e| e.kind == Kind::Slime).for_each(|e| {
                e.x = g.player.x;
                e.y = g.player.y + crate::Fx::from_int(20);
            });
        }
        assert_eq!(g.entities.enemies(), 0, "slime defeated");
    }

    #[test]
    fn contact_hurts_with_knockback_and_invincibility() {
        let mut g = arena_with(Kind::Beast, 112, 72);
        g.entities.slots[0].state = 3; // resting: stays put
        g.entities.slots[0].timer = 200;
        g.tick(Buttons::NONE);
        assert_eq!(g.hud.health, 4, "a beast hits for a full heart");
        assert!(g.player.iframes > 0);
        let health = g.hud.health;
        run(&mut g, Buttons::NONE, 5);
        assert_eq!(g.hud.health, health, "invincible for a while");
    }

    #[test]
    fn shield_blocks_rocks_from_the_front() {
        let mut g = arena_with(Kind::Rock, 112, 40);
        g.entities.slots[0].dir = Dir::Down;
        g.player.facing = Dir::Up;
        run(&mut g, Buttons::B, 40);
        assert_eq!(g.hud.health, 6, "blocked");
        assert_eq!(g.entities.slots[0].kind, Kind::None, "rock gone");

        let mut g = arena_with(Kind::Rock, 112, 40);
        g.entities.slots[0].dir = Dir::Down;
        g.player.facing = Dir::Down; // back turned
        run(&mut g, Buttons::B, 40);
        assert_eq!(g.hud.health, 5, "hit");
    }

    #[test]
    fn pickups() {
        let mut g = arena_with(Kind::Gem, 112, 64);
        g.hud.health = 3;
        g.entities.spawn(Entity::new(Kind::Heart, 112, 64));
        g.tick(Buttons::NONE);
        assert_eq!(g.hud.gems, 1);
        assert_eq!(g.hud.health, 5);
    }

    #[test]
    fn death_respawns_with_full_health() {
        let mut g = arena_with(Kind::Slime, 0, 0);
        g.hud.health = 0;
        g.tick(Buttons::NONE);
        assert!(matches!(g.mode(), Mode::Dying { .. }));
        run(&mut g, Buttons::NONE, u32::from(DYING_TICKS) + 40);
        assert!(matches!(g.mode(), Mode::GameOver { .. }));
        g.tick(Buttons::START);
        run(&mut g, Buttons::NONE, 40);
        assert_eq!(g.mode(), Mode::Play);
        assert_eq!(g.hud.health, g.hud.max_health);
        assert_eq!(g.location().0, maps::TESTROOM);
    }
}
