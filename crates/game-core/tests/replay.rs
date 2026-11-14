//! Replay ("golden hash") tests, PLAN.md §6.
//!
//! Each `tests/replays/*.replay` file is played on a fresh `Game::new(0)`.
//! The resulting `state_hash()` must equal the file's `#! hash` line. If you
//! change gameplay on purpose, regenerate the hashes with
//! `UPDATE_GOLDEN=1 cargo test -p game-core --test replay` and review the diff.
//!
//! Integration tests (files in `tests/`) are compiled as separate programs
//! with `std`, so they can read files even though game-core itself is no_std.

use game_core::replay::{self, runs};
use game_core::rng::Rng;
use game_core::world::Collide;
use game_core::{Buttons, Game, Mode};
use std::fs;
use std::path::PathBuf;

/// Panics if the player's hitbox overlaps a solid tile or leaves the room.
/// Only checked in normal play: during a scroll the player is between rooms.
fn assert_player_ok(g: &Game, context: &str) {
    if g.mode() != Mode::Play {
        return;
    }
    let (x, y, w, h) = g.player().hitbox();
    assert!(!g.room().rect_hits_solid(x, y, w, h), "{context}: player inside a wall at ({x},{y})");
    assert!(x >= 0 && y >= 0 && x + w <= 240 && y + h <= 144, "{context}: left the room");
}

#[test]
fn golden_replays() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/replays");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    // REPLAY_TRACE=1 prints the player's position after every run of input.
    let trace = std::env::var_os("REPLAY_TRACE").is_some();
    let mut count = 0;
    let mut failures = Vec::new();

    let mut paths: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    paths.sort();
    for path in paths.into_iter().filter(|p| p.extension().is_some_and(|e| e == "replay")) {
        count += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(&path).unwrap();

        // Play tick by tick so we can check invariants along the way.
        let mut g = replay::new_game(&text, 0).unwrap_or_else(|e| panic!("{name}: {e}"));
        for run in runs(&text) {
            let (buttons, n) = run.unwrap_or_else(|e| panic!("{name}: {e}"));
            for _ in 0..n {
                g.tick(buttons);
                assert_player_ok(&g, &format!("{name} tick {}", g.frame_count()));
            }
            if trace {
                let p = g.player();
                println!(
                    "{name}: {n:>4} {buttons:<12} -> x={} y={} facing={:?}",
                    p.x, p.y, p.facing
                );
            }
        }
        // Same result through the library's own player.
        let mut g2 = replay::new_game(&text, 0).unwrap();
        replay::play(&mut g2, &text).unwrap();
        assert_eq!(g.state_hash(), g2.state_hash());

        let actual = format!("0x{:08x}", g.state_hash());
        let expected =
            text.lines().find_map(|l| l.strip_prefix("#! hash ")).map(str::trim).unwrap_or("none");
        if update {
            let new = text.replace(&format!("#! hash {expected}"), &format!("#! hash {actual}"));
            fs::write(&path, new).unwrap();
            println!("{name}: hash set to {actual}");
        } else if actual != expected {
            failures.push(format!("{name}: expected {expected}, got {actual}"));
        }
    }
    assert!(count > 0, "no .replay files in {}", dir.display());
    assert!(
        failures.is_empty(),
        "golden hash mismatch (gameplay changed?):\n  {}\nIf intentional, rerun with UPDATE_GOLDEN=1.",
        failures.join("\n  ")
    );
}

/// Random button mashing for a long time must never put the player inside a
/// wall or outside the room.
#[test]
fn random_input_never_enters_walls() {
    for seed in 1..=8u32 {
        let mut rng = Rng::new(seed);
        let mut g = Game::new(seed);
        let mut buttons = Buttons::NONE;
        let mut hold = 0;
        for _ in 0..20_000 {
            if hold == 0 {
                buttons = Buttons(rng.next_u32() as u16 & Buttons::ALL.0);
                hold = 1 + rng.below(40);
            }
            hold -= 1;
            g.tick(buttons);
            assert_player_ok(&g, &format!("seed {seed} tick {}", g.frame_count()));
        }
    }
}

/// Same inputs, same result: two games fed identical input stay identical.
#[test]
fn simulation_is_deterministic() {
    let mut a = Game::new(99);
    let mut b = Game::new(99);
    let mut rng = Rng::new(5);
    for _ in 0..5_000 {
        let buttons = Buttons(rng.next_u32() as u16 & Buttons::ALL.0);
        a.tick(buttons);
        b.tick(buttons);
    }
    assert_eq!(a, b);
    assert_eq!(a.state_hash(), b.state_hash());
}
