//! Keyboard → GBA-style buttons (PLAN.md M1).
//!
//! | Button | Keys |
//! |---|---|
//! | D-pad | Arrow keys or WASD |
//! | A | Z |
//! | B | X |
//! | Start | Enter |
//! | Select | Shift |
//! | L / R | Q / E |

use game_core::Buttons;
use macroquad::prelude::{KeyCode, is_key_down};

const MAP: [(KeyCode, Buttons); 17] = [
    (KeyCode::Up, Buttons::UP),
    (KeyCode::W, Buttons::UP),
    (KeyCode::Down, Buttons::DOWN),
    (KeyCode::S, Buttons::DOWN),
    (KeyCode::Left, Buttons::LEFT),
    (KeyCode::A, Buttons::LEFT),
    (KeyCode::Right, Buttons::RIGHT),
    (KeyCode::D, Buttons::RIGHT),
    (KeyCode::Z, Buttons::A),
    (KeyCode::X, Buttons::B),
    (KeyCode::Enter, Buttons::START),
    (KeyCode::KpEnter, Buttons::START),
    (KeyCode::LeftShift, Buttons::SELECT),
    (KeyCode::RightShift, Buttons::SELECT),
    (KeyCode::Q, Buttons::L),
    (KeyCode::E, Buttons::R),
    (KeyCode::Space, Buttons::A),
];

/// Buttons currently held on the keyboard.
pub fn read() -> Buttons {
    MAP.iter().filter(|(k, _)| is_key_down(*k)).fold(Buttons::NONE, |acc, (_, b)| acc | *b)
}
