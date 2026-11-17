//! The options screen (F2): window scale, fullscreen, volumes and key
//! bindings. Drawn with the game's own font over the paused game; the game
//! does not tick while it is open.
//!
//! Controls: up/down choose, left/right change, A/Start/Enter to rebind a
//! key ("press a key", Escape cancels), B/Escape/F2 close (and save).

use crate::audio::MAX_STEP;
use crate::render::Renderer;
use crate::settings::{self, BUTTONS, MAX_SCALE, Settings, bindable, key_label};
use game_core::Buttons;
use macroquad::prelude::*;

const SCALE: usize = 0;
const FULLSCREEN: usize = 1;
const MUSIC: usize = 2;
const SOUND: usize = 3;
const FIRST_KEY: usize = 4;
const RESET: usize = FIRST_KEY + BUTTONS.len();
const CLOSE: usize = RESET + 1;
const ROWS: usize = CLOSE + 1;
/// UI row of the first menu line.
const TOP: i32 = 2;

/// What the options screen asks the main loop to do.
#[derive(Default)]
pub struct Changes {
    /// Window scale or fullscreen changed: apply them.
    pub window: bool,
    /// A volume changed.
    pub volume: bool,
    /// The screen was closed: store the settings.
    pub closed: bool,
}

#[derive(Default)]
pub struct Options {
    pub open: bool,
    cursor: usize,
    /// Waiting for a key to bind to `cursor`.
    capturing: bool,
    /// Buttons held last frame (to act on presses only).
    held: Buttons,
}

fn step(v: u8, max: u8, up: bool) -> u8 {
    if up { (v + 1).min(max) } else { v.saturating_sub(1) }
}

impl Options {
    pub fn open(&mut self, held: Buttons) {
        *self = Options { open: true, held, ..Default::default() };
    }

    /// Handle one frame of input. `pad` is everything held on the keyboard
    /// (with the current bindings) and gamepads; `key` the key pressed this
    /// frame, if any (`get_last_key_pressed`).
    pub fn update(&mut self, s: &mut Settings, pad: Buttons, key: Option<KeyCode>) -> Changes {
        let mut out = Changes::default();
        let pressed = Buttons(pad.0 & !self.held.0);
        self.held = pad;
        let last_key = key;

        if self.capturing {
            match last_key {
                Some(KeyCode::Escape) => self.capturing = false,
                Some(k) if bindable(k) => {
                    s.bind(self.cursor - FIRST_KEY, k);
                    self.capturing = false;
                    // The new key may be held right now; don't act on it.
                    self.held = Buttons::ALL;
                }
                _ => {}
            }
            return out;
        }

        let close =
            matches!(key, Some(KeyCode::Escape | KeyCode::F2)) || pressed.contains(Buttons::B);
        let activate = pressed.intersects(Buttons::A | Buttons::START);
        let (left, right) = (pressed.contains(Buttons::LEFT), pressed.contains(Buttons::RIGHT));

        if pressed.contains(Buttons::UP) {
            self.cursor = (self.cursor + ROWS - 1) % ROWS;
        }
        if pressed.contains(Buttons::DOWN) {
            self.cursor = (self.cursor + 1) % ROWS;
        }
        if left || right || (activate && self.cursor < FIRST_KEY) {
            // Activating a value row steps it up (wrapping), like "right".
            let up = right || activate;
            match self.cursor {
                SCALE => {
                    s.scale = if activate && s.scale == MAX_SCALE {
                        0
                    } else {
                        step(s.scale, MAX_SCALE, up)
                    };
                    out.window = true;
                }
                FULLSCREEN => {
                    s.fullscreen = !s.fullscreen;
                    out.window = true;
                }
                MUSIC => {
                    s.music = if activate && s.music == MAX_STEP {
                        0
                    } else {
                        step(s.music, MAX_STEP, up)
                    };
                    out.volume = true;
                }
                SOUND => {
                    s.sound = if activate && s.sound == MAX_STEP {
                        0
                    } else {
                        step(s.sound, MAX_STEP, up)
                    };
                    out.volume = true;
                }
                _ => {}
            }
        }
        if activate {
            match self.cursor {
                c if (FIRST_KEY..RESET).contains(&c) => self.capturing = true,
                RESET => s.keys = settings::default_keys(),
                CLOSE => self.open = false,
                _ => {}
            }
        }
        if close {
            self.open = false;
        }
        out.closed = !self.open;
        out
    }

    /// Draw the screen over the (already drawn) game.
    pub fn draw(&self, r: &Renderer, s: &Settings, pad_connected: bool) {
        // A full-screen panel in the font's own background colour.
        let blank = " ".repeat(30);
        for y in 0..20 {
            r.draw_text(0, y, &blank);
        }
        r.draw_text(11, 0, "OPTIONS");
        let bar = |v: u8| -> String {
            (0..MAX_STEP).map(|i| if i < v { '#' } else { '-' }).collect::<String>()
        };
        for row in 0..ROWS {
            let (label, value) = match row {
                SCALE => (
                    "WINDOW".to_owned(),
                    if s.scale == 0 { "AUTO".to_owned() } else { format!("{}X", s.scale) },
                ),
                FULLSCREEN => {
                    ("FULLSCREEN".to_owned(), if s.fullscreen { "ON" } else { "OFF" }.to_owned())
                }
                MUSIC => ("MUSIC".to_owned(), format!("[{}]", bar(s.music))),
                SOUND => ("SOUND".to_owned(), format!("[{}]", bar(s.sound))),
                RESET => ("RESET KEYS".to_owned(), String::new()),
                CLOSE => ("BACK".to_owned(), String::new()),
                _ => {
                    let i = row - FIRST_KEY;
                    let value = if self.capturing && row == self.cursor {
                        "PRESS A KEY".to_owned()
                    } else {
                        let names: Vec<String> =
                            s.keys[i].iter().flatten().map(|&k| key_label(k)).collect();
                        if names.is_empty() { "-".to_owned() } else { names.join(" / ") }
                    };
                    (BUTTONS[i].1.to_uppercase(), value)
                }
            };
            let y = TOP + row as i32;
            if row == self.cursor {
                r.draw_text(1, y, ">");
            }
            r.draw_text(3, y, &label);
            r.draw_text(14, y, &value);
        }
        let hint = if pad_connected { "GAMEPAD CONNECTED" } else { "F2/ESC: CLOSE" };
        r.draw_text(15 - hint.len() as i32 / 2, 19, hint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Press (and release) a button.
    fn press(o: &mut Options, s: &mut Settings, b: Buttons) -> Changes {
        let c = o.update(s, b, None);
        o.update(s, Buttons::NONE, None);
        c
    }

    #[test]
    fn change_values_and_rebind_a_key() {
        let mut s = Settings::default();
        let mut o = Options::default();
        o.open(Buttons::NONE);
        // Window scale: AUTO → 1X → 2X.
        assert!(press(&mut o, &mut s, Buttons::RIGHT).window);
        press(&mut o, &mut s, Buttons::RIGHT);
        assert_eq!(s.scale, 2);
        // Music down one step.
        press(&mut o, &mut s, Buttons::DOWN);
        press(&mut o, &mut s, Buttons::DOWN);
        assert!(press(&mut o, &mut s, Buttons::LEFT).volume);
        assert_eq!(s.music, 2);
        // Rebind A (row FIRST_KEY + 4) to J.
        for _ in MUSIC..FIRST_KEY + 4 {
            press(&mut o, &mut s, Buttons::DOWN);
        }
        press(&mut o, &mut s, Buttons::A);
        assert!(o.capturing);
        o.update(&mut s, Buttons::NONE, Some(KeyCode::F2)); // reserved: ignored
        assert!(o.capturing && o.open);
        o.update(&mut s, Buttons::NONE, Some(KeyCode::J));
        assert!(!o.capturing);
        assert_eq!(s.keys[4][0], Some(KeyCode::J));
        // Escape closes and asks for the settings to be stored.
        let c = o.update(&mut s, Buttons::NONE, Some(KeyCode::Escape));
        assert!(c.closed && !o.open);
    }

    #[test]
    fn held_button_does_not_repeat() {
        let mut s = Settings::default();
        let mut o = Options::default();
        o.open(Buttons::B); // B held when opening (e.g. from the pad)
        o.update(&mut s, Buttons::B, None);
        assert!(o.open, "B must be released and pressed again to close");
        o.update(&mut s, Buttons::NONE, None);
        o.update(&mut s, Buttons::B, None);
        assert!(!o.open);
    }

    #[test]
    fn reset_keys() {
        let mut s = Settings::default();
        s.bind(0, KeyCode::J);
        let mut o = Options::default();
        o.open(Buttons::NONE);
        press(&mut o, &mut s, Buttons::UP); // wraps to BACK
        press(&mut o, &mut s, Buttons::UP); // RESET KEYS
        press(&mut o, &mut s, Buttons::A);
        assert_eq!(s.keys, settings::default_keys());
        assert!(o.open);
    }
}
