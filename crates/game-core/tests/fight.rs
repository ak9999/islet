//! M5 acceptance: a scripted fight. A simple "fight bot" (like the M3
//! autopilot) clears the ARENA map, which holds one of each enemy type,
//! without dying. `RECORD_FIGHT=1` saves its inputs as
//! `tests/replays/m5_fight.replay` (a golden replay you can also watch:
//! `ISLET_REPLAY=crates/game-core/tests/replays/m5_fight.replay cargo xtask run`).

use game_core::entity::Kind;
use game_core::player::Dir;
use game_core::{Buttons, Game, Mode};
use game_data::maps;

/// Buttons for one tick: line up with the nearest enemy, face it, swing.
fn fight_bot(g: &Game, swung_last_tick: bool) -> Buttons {
    let pc = g.player().centre();
    let Some(target) = g
        .entities()
        .slots
        .iter()
        .filter(|e| e.kind.is_enemy() && e.hp > 0)
        .min_by_key(|e| (e.centre().0 - pc.0).abs() + (e.centre().1 - pc.1).abs())
    else {
        return Buttons::NONE;
    };
    let ec = target.centre();
    let (dx, dy) = (ec.0 - pc.0, ec.1 - pc.1);
    let step = |d: i32, pos: Buttons, neg: Buttons| if d > 0 { pos } else { neg };
    let (want, reach_ok) = if dx.abs() <= dy.abs() {
        if dx.abs() > 3 {
            return step(dx, Buttons::RIGHT, Buttons::LEFT);
        }
        (if dy > 0 { Dir::Down } else { Dir::Up }, dy.abs() <= 20)
    } else {
        if dy.abs() > 3 {
            return step(dy, Buttons::DOWN, Buttons::UP);
        }
        (if dx > 0 { Dir::Right } else { Dir::Left }, dx.abs() <= 22)
    };
    let press = match want {
        Dir::Down => Buttons::DOWN,
        Dir::Up => Buttons::UP,
        Dir::Left => Buttons::LEFT,
        Dir::Right => Buttons::RIGHT,
    };
    if !reach_ok || g.player().facing != want {
        press
    } else if swung_last_tick {
        Buttons::NONE // release A so the next press counts
    } else {
        Buttons::A
    }
}

#[test]
fn clear_the_arena() {
    let mut g = Game::new_at(0, maps::ARENA, 0);
    assert_eq!(g.entities().enemies(), 3, "slime, beast and octopus");
    let mut inputs = Vec::new();
    let mut last = Buttons::NONE;
    let mut lowest = g.hud().health;
    for _ in 0..3600 {
        if g.entities().enemies() == 0 {
            break;
        }
        let b = fight_bot(&g, last == Buttons::A);
        g.tick(b);
        inputs.push(b);
        last = b;
        lowest = lowest.min(g.hud().health);
        assert!(
            !matches!(g.mode(), Mode::Dying { .. }),
            "the bot died at tick {}",
            g.frame_count()
        );
    }
    assert_eq!(g.entities().enemies(), 0, "all enemies defeated by tick {}", g.frame_count());
    // Let puffs and drops settle, then pick nothing up.
    for _ in 0..60 {
        g.tick(Buttons::NONE);
        inputs.push(Buttons::NONE);
    }
    println!("cleared in {} ticks, lowest health {lowest}/6", g.frame_count());
    assert!(g.entities().slots.iter().all(|e| e.kind != Kind::Puff), "puffs finished");

    if std::env::var_os("RECORD_FIGHT").is_some() {
        let mut out = String::from(
            "# islet replay v1\n# M5 acceptance fight, recorded by tests/fight.rs (RECORD_FIGHT=1):\n\
             # clear the ARENA (slime, beast, octopus).\n#! start ARENA START\n#! hash 0x00000000\n",
        );
        let mut runs: Vec<(Buttons, u32)> = Vec::new();
        for &b in &inputs {
            match runs.last_mut() {
                Some((l, n)) if *l == b => *n += 1,
                _ => runs.push((b, 1)),
            }
        }
        for (b, n) in runs {
            out.push_str(&format!("{n} {b}\n"));
        }
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/replays/m5_fight.replay");
        std::fs::write(path, out).unwrap();
        println!("wrote {path}");
    }
}
