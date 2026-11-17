//! M9 acceptance (core part): save in the dungeon, "quit", reload, continue;
//! damaged save data is detected and handled. The frontends only store the
//! bytes; each one is checked separately (see docs/PROGRESS.md).

use game_core::items::Item;
use game_core::replay::{new_game, runs};
use game_core::save::{SAVE_SIZE, SaveData};
use game_core::{Buttons, Game, Mode};
use game_data::{maps, tiles};

/// The M7 walkthrough up to just after the grapple chest.
fn dungeon_game_with_grapple() -> Game {
    let text = include_str!("replays/m7_dungeon.replay");
    let mut g = new_game(text, 0).unwrap();
    'run: for r in runs(text) {
        let (b, n) = r.unwrap();
        for _ in 0..n {
            g.tick(b);
            if g.inventory().has(Item::Grapple) && g.mode() == Mode::Play {
                break 'run;
            }
        }
    }
    assert!(g.inventory().has(Item::Grapple));
    g
}

fn settle(g: &mut Game) {
    for _ in 0..60 {
        g.tick(Buttons::NONE);
    }
}

#[test]
fn save_in_the_dungeon_and_continue() {
    let mut g = dungeon_game_with_grapple();
    let _ = g.take_save_request(); // the autosave from entering the dungeon
    // Save from the pause menu.
    g.tick(Buttons::START);
    g.tick(Buttons::NONE);
    g.tick(Buttons::SELECT);
    assert!(g.take_save_request(), "SELECT in the menu asks for a save");
    let mut bytes = [0u8; SAVE_SIZE];
    g.save(&mut bytes);
    let (keys, health, max, flag_door) =
        (g.keys_held(), g.hud().health, g.hud().max_health, g.flag(1));
    // "Quit": the old game is simply replaced below.

    // "Reload": the title offers to continue.
    let mut g = Game::new_title_with_save(7, Some(&bytes));
    let mut row = [0u8; 30];
    g.ui().row_text(12, &mut row);
    assert!(String::from_utf8_lossy(&row).contains("CONTINUE"));
    g.tick(Buttons::START);
    settle(&mut g);
    assert_eq!(g.mode(), Mode::Play);
    assert_eq!(g.location(), (maps::DUNGEON, 1, 2), "back at the ruin's entrance");
    assert!(g.inventory().has(Item::Grapple), "items kept");
    assert_eq!((g.keys_held(), g.hud().health, g.hud().max_health), (keys, health, max));
    assert!(flag_door && g.flag(1), "the unlocked door stays unlocked");
    assert_eq!(g.room().tile(7, 0).0, tiles::D_FLOOR, "...and is drawn open");

    // `load` does the same without the title screen.
    let mut g2 = Game::new(3);
    g2.load(&bytes).unwrap();
    settle(&mut g2);
    assert_eq!(g2.location(), (maps::DUNGEON, 1, 2));
}

#[test]
fn damaged_save_is_detected_and_a_new_game_starts() {
    let mut bytes = [0u8; SAVE_SIZE];
    dungeon_game_with_grapple().save(&mut bytes);
    bytes[40] ^= 0xff; // damage the flags

    assert!(SaveData::read(&bytes).is_err());
    assert!(Game::new(1).load(&bytes).is_err(), "load reports the damage");

    let mut g = Game::new_title_with_save(7, Some(&bytes));
    let mut row = [0u8; 30];
    g.ui().row_text(12, &mut row);
    assert!(String::from_utf8_lossy(&row).contains("DAMAGED"), "the title says so");
    g.tick(Buttons::START);
    settle(&mut g);
    assert_eq!(g.location().0, maps::OVERWORLD, "a fresh game in the village");
    assert!(!g.inventory().has(Item::Grapple));
}

#[test]
fn new_game_from_title_ignores_the_save() {
    let mut bytes = [0u8; SAVE_SIZE];
    dungeon_game_with_grapple().save(&mut bytes);
    let mut g = Game::new_title_with_save(7, Some(&bytes));
    g.tick(Buttons::SELECT);
    settle(&mut g);
    assert_eq!(g.location().0, maps::OVERWORLD);
    assert!(g.take_save_request(), "the new game autosaves at its first entrance");
}
