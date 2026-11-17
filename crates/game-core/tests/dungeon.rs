//! M7 acceptance: the ruin is completable start to finish.
//!
//! A walkthrough bot plays the whole dungeon with the same path-finding idea
//! as the M3 tour, plus a few skills: fight until the room is clear, open a
//! chest, push a block or a locked door, fire the grapple, use the menu.
//! `RECORD_DUNGEON=1` saves its inputs as `tests/replays/m7_dungeon.replay`
//! (watch: `ISLET_REPLAY=crates/game-core/tests/replays/m7_dungeon.replay
//! cargo xtask run`).

use game_core::entity::Kind;
use game_core::items::Item;
use game_core::player::Dir;
use game_core::{Buttons, Game, Mode};
use game_data::{TILE_PIT, TILE_SOLID, maps, things, tiles};
use std::collections::VecDeque;

const RW: i32 = 15;
const RH: i32 = 9;

struct Bot {
    g: Game,
    inputs: Vec<Buttons>,
    last: Buttons,
}

impl Bot {
    fn tick(&mut self, b: Buttons) {
        self.g.tick(b);
        self.inputs.push(b);
        self.last = b;
        assert!(
            !matches!(self.g.mode(), Mode::Dying { .. } | Mode::GameOver { .. }),
            "the bot died at tick {} in room {:?}",
            self.g.frame_count(),
            self.g.location()
        );
    }

    fn press(&mut self, b: Buttons) {
        self.tick(b);
        self.tick(Buttons::NONE);
    }

    fn settle(&mut self) {
        while !matches!(self.g.mode(), Mode::Play) {
            if let Mode::Dialogue(_) = self.g.mode() {
                self.press(Buttons::A);
            } else {
                self.tick(Buttons::NONE);
            }
        }
    }

    fn map(&self) -> &'static game_data::MapData {
        &maps::MAPS[usize::from(self.g.location().0)]
    }

    /// Hitbox centre in global map pixels.
    fn centre(&self) -> (i32, i32) {
        let (_, rx, ry) = self.g.location();
        let (x, y, w, h) = self.g.player().hitbox();
        (i32::from(rx) * RW * 16 + x + w / 2, i32::from(ry) * RH * 16 + y + h / 2)
    }

    fn cell(&self) -> (i32, i32) {
        let (x, y) = self.centre();
        (x.div_euclid(16), y.div_euclid(16))
    }

    /// Can the player stand on global cell (gx, gy)? The current room uses
    /// its live state; other rooms the map data (with unlocked doors open).
    fn walkable(&self, gx: i32, gy: i32) -> bool {
        let (_, rx, ry) = self.g.location();
        let (crx, cry) = (gx.div_euclid(RW), gy.div_euclid(RH));
        let (lx, ly) = (gx.rem_euclid(RW), gy.rem_euclid(RH));
        if (crx, cry) == (i32::from(rx), i32::from(ry)) {
            let f = self.g.room().flags_at(lx, ly).0;
            return f & (TILE_SOLID | TILE_PIT) == 0;
        }
        let map = self.map();
        let Some(room) = map.room(crx, cry) else { return false };
        let f = room.flags[(ly * RW + lx) as usize];
        let ri = (cry * i32::from(map.rooms_w) + crx) as u8;
        let unlocked = map.things.iter().any(|t| {
            t.kind == things::KEY_DOOR
                && t.room == ri
                && (i32::from(t.x) >> 4, i32::from(t.y) >> 4) == (lx, ly)
                && self.g.flag(t.b)
        });
        unlocked || f & (TILE_SOLID | TILE_PIT) == 0
    }

    fn path(&self, from: (i32, i32), to: (i32, i32)) -> Option<Vec<(i32, i32)>> {
        let map = self.map();
        let (w, h) = (i32::from(map.rooms_w) * RW, i32::from(map.rooms_h) * RH);
        let idx = |(x, y): (i32, i32)| (y * w + x) as usize;
        let mut prev = vec![None; (w * h) as usize];
        let mut q = VecDeque::from([from]);
        prev[idx(from)] = Some(from);
        while let Some(c) = q.pop_front() {
            if c == to {
                let mut p = vec![c];
                let mut cur = c;
                while cur != from {
                    cur = prev[idx(cur)]?;
                    p.push(cur);
                }
                p.reverse();
                return Some(p);
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (c.0 + dx, c.1 + dy);
                if (0..w).contains(&n.0)
                    && (0..h).contains(&n.1)
                    && prev[idx(n)].is_none()
                    && self.walkable(n.0, n.1)
                {
                    prev[idx(n)] = Some(c);
                    q.push_back(n);
                }
            }
        }
        None
    }

    fn steer(&self, target: (i32, i32)) -> Buttons {
        let (px, py) = self.centre();
        let (dx, dy) = (target.0 - px, target.1 - py);
        let mut b = Buttons::NONE;
        let horiz = if dx > 0 { Buttons::RIGHT } else { Buttons::LEFT };
        let vert = if dy > 0 { Buttons::DOWN } else { Buttons::UP };
        if dx.abs() >= dy.abs() {
            b |= horiz;
            if dy.abs() > 2 {
                b |= vert;
            }
        } else {
            b |= vert;
            if dx.abs() > 2 {
                b |= horiz;
            }
        }
        b
    }

    /// Walk to global cell `goal` (centred within 3 px).
    fn go(&mut self, goal: (i32, i32), what: &str) {
        for _ in 0..4000 {
            if !matches!(self.g.mode(), Mode::Play) {
                self.settle();
                continue;
            }
            let here = self.cell();
            let (px, py) = self.centre();
            let (gx, gy) = (goal.0 * 16 + 8, goal.1 * 16 + 8);
            if here == goal && (px - gx).abs() <= 3 && (py - gy).abs() <= 3 {
                return;
            }
            let next = if here == goal {
                goal
            } else {
                let p = self
                    .path(here, goal)
                    .unwrap_or_else(|| panic!("{what}: no path from {here:?} to {goal:?}"));
                p[1]
            };
            let b = self.steer((next.0 * 16 + 8, next.1 * 16 + 8));
            self.tick(b);
        }
        panic!("{what}: not reached; at {:?}", self.cell());
    }

    fn face(&mut self, dir: Dir) {
        let b = match dir {
            Dir::Up => Buttons::UP,
            Dir::Down => Buttons::DOWN,
            Dir::Left => Buttons::LEFT,
            Dir::Right => Buttons::RIGHT,
        };
        self.tick(b);
        self.tick(Buttons::NONE);
        assert_eq!(self.g.player().facing, dir);
    }

    /// Fight until no enemies are left in the room.
    fn fight(&mut self, what: &str) {
        for _ in 0..6000 {
            self.settle();
            let pc = self.g.player().centre();
            let Some(e) = self
                .g
                .entities()
                .slots
                .iter()
                .filter(|e| e.kind.is_enemy() && e.hp > 0)
                .min_by_key(|e| (e.centre().0 - pc.0).abs() + (e.centre().1 - pc.1).abs())
                .copied()
            else {
                // Let the last one finish its knockback and puff.
                for _ in 0..60 {
                    if self.g.entities().enemies() == 0 {
                        return;
                    }
                    self.tick(Buttons::NONE);
                }
                return;
            };
            // Nearest point of the enemy's hitbox.
            let (x, y, w, h) = e.hitbox();
            let (ex, ey) = (pc.0.clamp(x, x + w - 1), pc.1.clamp(y, y + h - 1));
            let (dx, dy) = (ex - pc.0, ey - pc.1);
            let step = |d: i32, p: Buttons, n: Buttons| if d > 0 { p } else { n };
            let b = if dx.abs() <= dy.abs() {
                if dx.abs() > 3 {
                    step(dx, Buttons::RIGHT, Buttons::LEFT)
                } else {
                    let want = if dy > 0 { Dir::Down } else { Dir::Up };
                    self.attack_or_turn(want, dy.abs() <= 14)
                }
            } else if dy.abs() > 3 {
                step(dy, Buttons::DOWN, Buttons::UP)
            } else {
                let want = if dx > 0 { Dir::Right } else { Dir::Left };
                self.attack_or_turn(want, dx.abs() <= 16)
            };
            self.tick(b);
        }
        panic!("{what}: fight took too long");
    }

    fn attack_or_turn(&self, want: Dir, in_reach: bool) -> Buttons {
        let press = match want {
            Dir::Down => Buttons::DOWN,
            Dir::Up => Buttons::UP,
            Dir::Left => Buttons::LEFT,
            Dir::Right => Buttons::RIGHT,
        };
        // The sword is on A in this walkthrough.
        if !in_reach || self.g.player().facing != want {
            press
        } else if self.last == Buttons::A {
            Buttons::NONE
        } else {
            Buttons::A
        }
    }

    /// Open the chest at global cell `chest`, standing below it.
    fn open_chest(&mut self, chest: (i32, i32), what: &str) {
        self.go((chest.0, chest.1 + 1), what);
        self.face(Dir::Up);
        self.press(Buttons::A);
        assert!(matches!(self.g.mode(), Mode::Dialogue(_)), "{what}: chest didn't open");
        self.settle();
    }

    /// Hold `dir` until `done` or the tick limit.
    fn push_until(&mut self, dir: Buttons, what: &str, done: impl Fn(&Game) -> bool) {
        for _ in 0..300 {
            if done(&self.g) {
                self.tick(Buttons::NONE);
                return;
            }
            self.tick(dir);
        }
        panic!("{what}: pushing didn't work");
    }

    /// In the pause menu, put `item` on B.
    fn put_on_b(&mut self, item: Item) {
        self.press(Buttons::START);
        let list = self.g.inventory().list();
        let row = list.iter().position(|&i| i == item).expect("item owned");
        for _ in 0..row {
            self.press(Buttons::DOWN);
        }
        self.press(Buttons::B);
        self.press(Buttons::START);
        assert_eq!(self.g.inventory().b, item);
    }
}

fn g(rx: i32, ry: i32, x: i32, y: i32) -> (i32, i32) {
    (rx * RW + x, ry * RH + y)
}

#[test]
fn complete_the_ruin() {
    let mut b =
        Bot { g: Game::new_at(0, maps::DUNGEON, 0), inputs: Vec::new(), last: Buttons::NONE };

    // West room: clear the slimes, open the chest: small key #1.
    b.go(g(0, 2, 8, 4), "west room");
    b.fight("west slimes");
    b.open_chest(g(0, 2, 3, 2), "key 1 chest");
    assert_eq!(b.g.keys_held(), 1);

    // Unlock the entrance's north door (walking up into it is enough).
    b.go(g(1, 2, 7, 1), "below the locked door");
    b.push_until(Buttons::UP, "unlock north door", |g| g.room().tile(7, 0).0 == tiles::D_FLOOR);
    assert_eq!(b.g.keys_held(), 0, "the key was used");

    // Hub: push the block right onto the switch; the east shutter opens.
    b.go(g(1, 1, 7, 6), "hub");
    for _ in 0..6 {
        let block = b.g.entities().slots.iter().find(|e| e.kind == Kind::Block).copied().unwrap();
        if b.g.room().tile(8, 6).0 == tiles::SWITCH_DOWN {
            break;
        }
        let (bx, by) = (block.x.floor() >> 4, block.y.floor() >> 4);
        b.go(g(1, 1, bx - 1, by), "behind the block");
        b.push_until(Buttons::RIGHT, "push block", |g| {
            g.entities().slots.iter().any(|e| e.kind == Kind::Block && e.state == 1)
        });
        while b.g.entities().slots.iter().any(|e| e.kind == Kind::Block && e.state == 1) {
            b.tick(Buttons::NONE);
        }
    }
    assert_eq!(b.g.room().tile(8, 6).0, tiles::SWITCH_DOWN, "block on the switch");
    assert_eq!(b.g.room().tile(14, 4).0, tiles::D_FLOOR, "east shutter open");

    // East room: doors shut behind us; clear it, take small key #2.
    b.go(g(2, 1, 3, 4), "east room");
    assert_eq!(b.g.room().tile(0, 4).0, tiles::SHUTTER, "shut in");
    b.fight("east room");
    b.open_chest(g(2, 1, 11, 2), "key 2 chest");
    assert_eq!(b.g.keys_held(), 1);

    // Around through the pit room and the entrance, back to the hub, then
    // west to the mini-boss.
    b.go(g(0, 1, 11, 4), "mini-boss room");
    b.fight("mini-boss");
    assert_eq!(b.g.entities().enemies(), 0);

    // North: the grapple chest. Put the grapple on B.
    b.open_chest(g(0, 0, 7, 3), "grapple chest");
    assert!(b.g.inventory().has(Item::Grapple));
    b.put_on_b(Item::Grapple);

    // Back to the hub, grapple across the pits to the brazier.
    b.go(g(1, 1, 6, 4), "hub, below the brazier");
    b.tick(Buttons::UP); // face up (one step: not into the pit)
    b.tick(Buttons::NONE);
    b.press(Buttons::B);
    for _ in 0..80 {
        b.tick(Buttons::NONE);
    }
    assert_eq!(b.cell().1, g(1, 1, 0, 1).1, "pulled across the pits");
    assert_eq!(b.g.mode(), Mode::Play, "didn't fall");

    // Shield back on B for the boss.
    b.put_on_b(Item::Shield);

    // North room: open the boss door with key #2.
    b.go(g(1, 0, 13, 4), "before the boss door");
    b.push_until(Buttons::RIGHT, "unlock boss door", |g| g.room().tile(14, 4).0 == tiles::D_FLOOR);

    // The boss.
    b.go(g(2, 0, 2, 4), "boss room");
    b.fight("boss");
    // Its heart container.
    let max = b.g.hud().max_health;
    let c =
        b.g.entities()
            .slots
            .iter()
            .find(|e| e.kind == Kind::Container)
            .copied()
            .expect("container");
    b.go(g(2, 0, (c.x.floor() + 8) >> 4, (c.y.floor() + 8) >> 4), "heart container");
    for _ in 0..10 {
        b.tick(Buttons::NONE);
    }
    assert_eq!(b.g.hud().max_health, max + 2, "one more heart");

    // Stairs out (behind the shutter that opened with the boss). Leaving the
    // ruin with the boss beaten rolls the credits once.
    b.go(g(2, 0, 7, 1), "stairs");
    b.settle();
    assert!(b.g.flag(game_core::modes::CREDITS_FLAG), "the ending credits rolled");
    for _ in 0..40 {
        b.tick(Buttons::NONE);
    }
    assert_eq!(b.g.location().0, maps::OVERWORLD, "out of the ruin");
    println!("ruin completed in {} ticks", b.g.frame_count());

    if std::env::var_os("RECORD_DUNGEON").is_some() {
        let mut out = String::from(
            "# islet replay v1\n# M7 acceptance: the whole ruin, by tests/dungeon.rs (RECORD_DUNGEON=1).\n\
             #! start DUNGEON ENTRANCE\n#! hash 0x00000000\n",
        );
        let mut runs: Vec<(Buttons, u32)> = Vec::new();
        for &x in &b.inputs {
            match runs.last_mut() {
                Some((l, n)) if *l == x => *n += 1,
                _ => runs.push((x, 1)),
            }
        }
        for (x, n) in runs {
            out.push_str(&format!("{n} {x}\n"));
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/replays/m7_dungeon.replay");
        std::fs::write(path, out).unwrap();
    }
}
