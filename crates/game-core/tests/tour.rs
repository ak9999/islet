//! M3 acceptance: walk across all 16 overworld rooms, into the house and back.
//!
//! Instead of a hand-written route, an "autopilot" finds paths over the
//! map's collision data (breadth-first search) and presses the D-pad to
//! follow them, exactly like a player would. So the test keeps working when
//! the maps are edited, as long as everything stays reachable.
//!
//! `RECORD_TOUR=1 cargo test -p game-core --test tour` also writes the
//! inputs to `tests/replays/m3_tour.replay` (then run the replay tests with
//! `UPDATE_GOLDEN=1` to fill in its hash). You can watch it on desktop:
//! `ISLET_REPLAY=crates/game-core/tests/replays/m3_tour.replay cargo xtask run`.

use game_core::{Buttons, Game, Mode};
use game_data::{MapData, TILE_SOLID, maps};
use std::collections::{BTreeSet, VecDeque};

const RW: i32 = 15;
const RH: i32 = 9;

fn map_of(g: &Game) -> &'static MapData {
    &maps::MAPS[usize::from(g.location().0)]
}

fn walkable(map: &MapData, gx: i32, gy: i32) -> bool {
    let (rx, ry) = (gx.div_euclid(RW), gy.div_euclid(RH));
    let (lx, ly) = (gx.rem_euclid(RW), gy.rem_euclid(RH));
    map.room(rx, ry).is_some_and(|r| r.flags[(ly * RW + lx) as usize] & TILE_SOLID == 0)
}

/// Centre of the player's hitbox in global map pixels.
fn player_centre(g: &Game) -> (i32, i32) {
    let (_, rx, ry) = g.location();
    let (x, y, w, h) = g.player().hitbox();
    (i32::from(rx) * RW * 16 + x + w / 2, i32::from(ry) * RH * 16 + y + h / 2)
}

fn bfs(map: &MapData, from: (i32, i32), to: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    let (w, h) = (i32::from(map.rooms_w) * RW, i32::from(map.rooms_h) * RH);
    let idx = |(x, y): (i32, i32)| (y * w + x) as usize;
    let mut prev = vec![None; (w * h) as usize];
    let mut queue = VecDeque::from([from]);
    prev[idx(from)] = Some(from);
    while let Some(c) = queue.pop_front() {
        if c == to {
            let mut path = vec![c];
            let mut cur = c;
            while cur != from {
                cur = prev[idx(cur)]?;
                path.push(cur);
            }
            path.reverse();
            return Some(path);
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (c.0 + dx, c.1 + dy);
            if n.0 >= 0
                && n.1 >= 0
                && n.0 < w
                && n.1 < h
                && prev[idx(n)].is_none()
                && walkable(map, n.0, n.1)
            {
                prev[idx(n)] = Some(c);
                queue.push_back(n);
            }
        }
    }
    None
}

/// Buttons that move the player from its position towards cell `next`.
fn steer(g: &Game, next: (i32, i32)) -> Buttons {
    let (px, py) = player_centre(g);
    let (tx, ty) = (next.0 * 16 + 8, next.1 * 16 + 8);
    let (dx, dy) = (tx - px, ty - py);
    let mut b = Buttons::NONE;
    let horiz = |d: i32| if d > 0 { Buttons::RIGHT } else { Buttons::LEFT };
    let vert = |d: i32| if d > 0 { Buttons::DOWN } else { Buttons::UP };
    if dx.abs() >= dy.abs() {
        b |= horiz(dx);
        if dy.abs() > 2 {
            b |= vert(dy);
        }
    } else {
        b |= vert(dy);
        if dx.abs() > 2 {
            b |= horiz(dx);
        }
    }
    b
}

struct Pilot {
    g: Game,
    inputs: Vec<Buttons>,
    visited: BTreeSet<(u8, u8, u8)>,
}

impl Pilot {
    fn tick(&mut self, b: Buttons) {
        let before = (self.g.location(), std::mem::discriminant(&self.g.mode()));
        self.g.tick(b);
        let after = (self.g.location(), std::mem::discriminant(&self.g.mode()));
        if before != after && std::env::var_os("TOUR_TRACE").is_some() {
            println!("tick {}: {:?} {:?}", self.g.frame_count(), self.g.location(), self.g.mode());
        }
        self.inputs.push(b);
        self.visited.insert(self.g.location());
    }

    /// Walk until the hitbox centre is inside global cell `goal` of the
    /// current map, or the map changes (a warp). Panics if it takes too long.
    fn go(&mut self, goal: (i32, i32), what: &str) {
        let start_map = self.g.location().0;
        for _ in 0..3000 {
            if self.g.mode() != Mode::Play {
                self.tick(Buttons::NONE);
                continue;
            }
            if self.g.location().0 != start_map {
                return;
            }
            let (px, py) = player_centre(&self.g);
            let here = (px.div_euclid(16), py.div_euclid(16));
            if here == goal {
                return;
            }
            let map = map_of(&self.g);
            let path =
                bfs(map, here, goal).unwrap_or_else(|| panic!("{what}: no path from {here:?}"));
            let b = steer(&self.g, path[1]);
            self.tick(b);
        }
        panic!("{what}: not reached after 3000 ticks, at {:?}", player_centre(&self.g));
    }

    /// Let any fade/scroll finish.
    fn settle(&mut self) {
        while self.g.mode() != Mode::Play {
            self.tick(Buttons::NONE);
        }
    }
}

#[test]
fn tour_all_rooms_and_the_house() {
    // This test is about rooms and warps, so enemies are switched off.
    let mut g = Game::new(0);
    g.set_peaceful(true);
    let mut p = Pilot { g, inputs: Vec::new(), visited: BTreeSet::new() };
    assert_eq!(p.g.location().0, maps::OVERWORLD);

    // Snake through the 4×4 overworld, aiming for each room's centre tile.
    let mut order = Vec::new();
    for ry in 0..4 {
        for i in 0..4 {
            let rx = if ry % 2 == 0 { i } else { 3 - i };
            order.push((rx, ry));
        }
    }
    for (rx, ry) in order {
        p.go((rx * RW + 7, ry * RH + 4), &format!("room ({rx},{ry})"));
    }
    let rooms: BTreeSet<_> =
        p.visited.iter().filter(|(m, ..)| *m == maps::OVERWORLD).map(|&(_, x, y)| (x, y)).collect();
    assert_eq!(rooms.len(), 16, "visited {rooms:?}");

    // Into the house: the door is the warp in the village (room 1,1).
    let ow = &maps::MAPS[usize::from(maps::OVERWORLD)];
    let door = ow.warps.iter().find(|w| w.map == maps::HOUSE).expect("house door warp");
    let door_cell = (
        i32::from(door.room % ow.rooms_w) * RW + i32::from(door.x) / 16,
        i32::from(door.room / ow.rooms_w) * RH + i32::from(door.y) / 16,
    );
    p.go(door_cell, "house door");
    p.settle();
    assert_eq!(p.g.location().0, maps::HOUSE, "entered the house");

    // And back out through the exit warp.
    let house = &maps::MAPS[usize::from(maps::HOUSE)];
    let exit = house.warps.first().expect("house exit warp");
    p.go((i32::from(exit.x) / 16, i32::from(exit.y) / 16), "house exit");
    p.settle();
    assert_eq!(p.g.location(), (maps::OVERWORLD, 1, 1), "back in the village");
    // Standing in front of the door must not warp straight back in.
    for _ in 0..30 {
        p.tick(Buttons::NONE);
    }
    assert_eq!(p.g.location().0, maps::OVERWORLD);

    if std::env::var_os("RECORD_TOUR").is_some() {
        let mut out = String::from(
            "# islet replay v1\n# M3 acceptance tour, recorded by tests/tour.rs (RECORD_TOUR=1):\n\
             # all 16 overworld rooms, into the house and back out.\n#! peaceful\n#! hash 0x00000000\n",
        );
        let mut runs: Vec<(Buttons, u32)> = Vec::new();
        for &b in &p.inputs {
            match runs.last_mut() {
                Some((last, n)) if *last == b => *n += 1,
                _ => runs.push((b, 1)),
            }
        }
        for (b, n) in runs {
            out.push_str(&format!("{n} {b}\n"));
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/replays/m3_tour.replay");
        std::fs::write(path, out).unwrap();
        println!("wrote {path} ({} ticks)", p.inputs.len());
    }
}
