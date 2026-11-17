//! Keyboard → GBA-style buttons, using the key bindings from the settings
//! (defaults in `settings::default_keys`):
//!
//! | Button | Keys |
//! |---|---|
//! | D-pad | WASD or arrow keys |
//! | A | Z or Space |
//! | B | X |
//! | Start | Enter |
//! | Select | Shift |
//! | L / R | Q / E |

use crate::settings::Settings;
use game_core::Buttons;
use macroquad::prelude::is_key_down;

/// Buttons currently held on the keyboard.
pub fn read(settings: &Settings) -> Buttons {
    settings.buttons(is_key_down)
}
