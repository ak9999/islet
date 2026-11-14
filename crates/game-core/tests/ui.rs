//! M6 acceptance: talk to 3 NPCs, assign items, pause works everywhere.
//!
//! `RECORD_TALK=1 cargo test -p game-core --test ui` saves the talking part
//! as `tests/replays/m6_talk.replay` (watch it with `ISLET_REPLAY=...`).

use game_core::entity::Kind;
use game_core::items::Item;
use game_core::world::Collide;
use game_core::{Buttons, Game, Mode};
use game_data::maps;
use std::collections::{BTreeSet, VecDeque};

/// Plays a game while recording inputs.
struct Player {
    g: Game,
    inputs: Vec<Buttons>,
}

impl Player {
    fn tick(&mut self, b: Buttons) {
        self.g.tick(b);
        self.inputs.push(b);
    }

    fn press(&mut self, b: Buttons) {
        self.tick(b);
        self.tick(Buttons::NONE);
    }

    fn cell(&self) -> (i32, i32) {
        let (x, y, w, h) = self.g.player().hitbox();
        ((x + w / 2) >> 4, (y + h / 2) >> 4)
    }

    /// Walk to room cell `goal` (BFS over the current room's collision,
    /// which includes villagers).
    fn walk_to(&mut self, goal: (i32, i32)) {
        for _ in 0..600 {
            let here = self.cell();
            if here == goal {
                // Settle onto the cell centre a little.
                return;
            }
            let path = bfs(self.g.room(), here, goal).expect("path to goal");
            let next = path[1];
            let (x, y, w, h) = self.g.player().hitbox();
            let (dx, dy) = (next.0 * 16 + 8 - (x + w / 2), next.1 * 16 + 8 - (y + h / 2));
            let mut b = Buttons::NONE;
            if dx.abs() >= dy.abs() {
                b |= if dx > 0 { Buttons::RIGHT } else { Buttons::LEFT };
                if dy.abs() > 2 {
                    b |= if dy > 0 { Buttons::DOWN } else { Buttons::UP };
                }
            } else {
                b |= if dy > 0 { Buttons::DOWN } else { Buttons::UP };
                if dx.abs() > 2 {
                    b |= if dx > 0 { Buttons::RIGHT } else { Buttons::LEFT };
                }
            }
            self.tick(b);
        }
        panic!("could not reach {goal:?}, at {:?}", self.cell());
    }

    /// Read the open dialogue to the end (A to finish each page / go on).
    /// Returns how many pages there were.
    fn read_dialogue(&mut self) -> u32 {
        let mut pages = 1;
        for _ in 0..200 {
            let Mode::Dialogue(d) = self.g.mode() else { return pages };
            let page = d.page;
            self.press(Buttons::A);
            if let Mode::Dialogue(d2) = self.g.mode()
                && d2.page != page
            {
                pages += 1;
            }
        }
        panic!("dialogue never closed");
    }
}

fn bfs(room: &game_core::world::Room, from: (i32, i32), to: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    let mut prev = vec![None; 15 * 9];
    let idx = |(x, y): (i32, i32)| (y * 15 + x) as usize;
    let mut q = VecDeque::from([from]);
    prev[idx(from)] = Some(from);
    while let Some(c) = q.pop_front() {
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
            if (0..15).contains(&n.0)
                && (0..9).contains(&n.1)
                && prev[idx(n)].is_none()
                && !room.solid_tile(n.0, n.1)
            {
                prev[idx(n)] = Some(c);
                q.push_back(n);
            }
        }
    }
    None
}

#[test]
fn read_the_sign_and_talk_to_three_villagers() {
    let mut p = Player { g: Game::new(0), inputs: Vec::new() };
    p.g.set_peaceful(true);

    // The sign is right below the start spawn, and the player faces down.
    p.press(Buttons::A);
    let Mode::Dialogue(d) = p.g.mode() else { panic!("sign didn't open a dialogue") };
    assert!(d.page_text().starts_with("WELCOME TO ISLET"));
    // Typewriter: after a few ticks only part of the page is visible.
    p.tick(Buttons::NONE);
    p.tick(Buttons::NONE);
    let Mode::Dialogue(d) = p.g.mode() else { panic!() };
    assert!(usize::from(d.shown) < d.page_text().len());
    assert_eq!(p.read_dialogue(), 2, "the sign has two pages");
    assert_eq!(p.g.mode(), Mode::Play);

    // Talk to each villager from the cell below it, facing up.
    let npcs: Vec<(i32, i32, u16)> =
        p.g.entities()
            .slots
            .iter()
            .filter(|e| e.kind == Kind::Npc)
            .map(|e| (e.x.floor() >> 4, e.y.floor() >> 4, e.timer))
            .collect();
    assert_eq!(npcs.len(), 3, "three villagers in the village");
    let mut heard = BTreeSet::new();
    for (nx, ny, text) in npcs {
        p.walk_to((nx, ny + 1));
        for _ in 0..8 {
            p.tick(Buttons::UP); // face the villager and lean against it
        }
        p.tick(Buttons::NONE);
        p.press(Buttons::A);
        let Mode::Dialogue(d) = p.g.mode() else {
            panic!("villager at ({nx},{ny}) didn't talk; player at {:?}", p.cell())
        };
        assert_eq!(d.text, text);
        heard.insert(d.text);
        p.read_dialogue();
        // The villager now faces the player.
        let e =
            p.g.entities().slots.iter().find(|e| e.kind == Kind::Npc && e.timer == text).unwrap();
        assert_eq!(e.dir, game_core::player::Dir::Down);
    }
    assert_eq!(heard.len(), 3);

    if std::env::var_os("RECORD_TALK").is_some() {
        let mut out = String::from(
            "# islet replay v1\n# M6 acceptance: read the sign, talk to the three villagers.\n\
             #! peaceful\n#! hash 0x00000000\n",
        );
        let mut runs: Vec<(Buttons, u32)> = Vec::new();
        for &b in &p.inputs {
            match runs.last_mut() {
                Some((l, n)) if *l == b => *n += 1,
                _ => runs.push((b, 1)),
            }
        }
        for (b, n) in runs {
            out.push_str(&format!("{n} {b}\n"));
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/replays/m6_talk.replay");
        std::fs::write(path, out).unwrap();
    }
}

#[test]
fn assign_items_to_buttons() {
    let mut p = Player { g: Game::new_at(0, maps::TESTROOM, 0), inputs: Vec::new() };
    assert_eq!((p.g.inventory().a, p.g.inventory().b), (Item::Sword, Item::Shield));

    p.press(Buttons::START);
    assert_eq!(p.g.mode(), Mode::Pause { cursor: 0 });
    p.press(Buttons::DOWN); // cursor on the shield
    p.press(Buttons::A); // shield -> A (sword moves to B)
    assert_eq!((p.g.inventory().a, p.g.inventory().b), (Item::Shield, Item::Sword));
    p.press(Buttons::START);
    assert_eq!(p.g.mode(), Mode::Play);

    // B now swings the sword; A raises the shield.
    p.tick(Buttons::B);
    assert!(p.g.player().swing > 0, "B swings");
    for _ in 0..20 {
        p.tick(Buttons::NONE);
    }
    p.tick(Buttons::A);
    p.tick(Buttons::A);
    assert!(p.g.player().shield, "holding A raises the shield");
    assert_eq!(p.g.player().swing, 0);
}

#[test]
fn pause_works_everywhere() {
    for (map, spawn) in
        [(maps::OVERWORLD, 0), (maps::HOUSE, 0), (maps::ARENA, 0), (maps::TESTROOM, 0)]
    {
        let mut g = Game::new_at(0, map, spawn);
        for _ in 0..30 {
            g.tick(Buttons::RIGHT);
        }
        g.tick(Buttons::START);
        assert!(matches!(g.mode(), Mode::Pause { .. }), "map {map}");
        let frozen = (g.player().x, g.player().y, g.entities().clone(), g.hud());
        for _ in 0..120 {
            g.tick(Buttons::LEFT); // moving the cursor/stick must not move the game
        }
        assert_eq!(
            (g.player().x, g.player().y, g.entities().clone(), g.hud()),
            frozen,
            "map {map}"
        );
        // The menu is on screen.
        let mut row = [0u8; 30];
        g.ui().row_text(4, &mut row);
        assert!(String::from_utf8_lossy(&row).contains("INVENTORY"));
        g.tick(Buttons::NONE);
        g.tick(Buttons::START);
        assert_eq!(g.mode(), Mode::Play, "map {map}");
    }
}
