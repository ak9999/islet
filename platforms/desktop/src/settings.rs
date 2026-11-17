//! Desktop settings (PLAN.md M10): window scale, fullscreen, volumes and key
//! bindings. Stored as a small text file next to the save (in the browser:
//! `localStorage`), one `name = value` per line, so it can also be edited by
//! hand. Unknown or broken lines are ignored and fall back to the defaults.

use crate::storage::{self, Slot};
use game_core::Buttons;
use macroquad::prelude::KeyCode;

/// The game buttons, in the order the options screen lists them.
pub const BUTTONS: [(Buttons, &str); 10] = [
    (Buttons::UP, "up"),
    (Buttons::DOWN, "down"),
    (Buttons::LEFT, "left"),
    (Buttons::RIGHT, "right"),
    (Buttons::A, "a"),
    (Buttons::B, "b"),
    (Buttons::START, "start"),
    (Buttons::SELECT, "select"),
    (Buttons::L, "l"),
    (Buttons::R, "r"),
];

/// Largest fixed window scale offered (6 × 240 = 1440 pixels wide).
pub const MAX_SCALE: u8 = 6;

/// Keys with a fixed meaning that can't be bound to a game button.
pub const RESERVED: [KeyCode; 9] = [
    KeyCode::Escape,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F11,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::LeftBracket,
    KeyCode::RightBracket,
    KeyCode::Unknown,
];

/// Each button has two keys: the first is the one you rebind, the second a
/// fixed alternative (arrow keys for the d-pad etc.).
pub type Binding = [Option<KeyCode>; 2];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// Window scale: 0 = as large as fits, 1..=MAX_SCALE fixed.
    pub scale: u8,
    pub fullscreen: bool,
    /// Volume steps, 0..=audio::MAX_STEP.
    pub music: u8,
    pub sound: u8,
    /// Keys per button, in `BUTTONS` order.
    pub keys: [Binding; 10],
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { scale: 0, fullscreen: false, music: 3, sound: 4, keys: default_keys() }
    }
}

/// The M1 keyboard layout.
pub fn default_keys() -> [Binding; 10] {
    use KeyCode::*;
    [
        [Some(W), Some(Up)],
        [Some(S), Some(Down)],
        [Some(A), Some(Left)],
        [Some(D), Some(Right)],
        [Some(Z), Some(Space)],
        [Some(X), None],
        [Some(Enter), Some(KpEnter)],
        [Some(LeftShift), Some(RightShift)],
        [Some(Q), None],
        [Some(E), None],
    ]
}

/// Keys that can be named in the settings file.
const KEYS: [KeyCode; 79] = {
    use KeyCode::*;
    [
        A,
        B,
        C,
        D,
        E,
        F,
        G,
        H,
        I,
        J,
        K,
        L,
        M,
        N,
        O,
        P,
        Q,
        R,
        S,
        T,
        U,
        V,
        W,
        X,
        Y,
        Z,
        Key0,
        Key1,
        Key2,
        Key3,
        Key4,
        Key5,
        Key6,
        Key7,
        Key8,
        Key9,
        Space,
        Apostrophe,
        Comma,
        Period,
        Slash,
        Semicolon,
        Backslash,
        GraveAccent,
        Enter,
        Tab,
        Backspace,
        Insert,
        Delete,
        Right,
        Left,
        Down,
        Up,
        PageUp,
        PageDown,
        Home,
        End,
        Kp0,
        Kp1,
        Kp2,
        Kp3,
        Kp4,
        Kp5,
        Kp6,
        Kp7,
        Kp8,
        Kp9,
        KpDecimal,
        KpDivide,
        KpMultiply,
        KpSubtract,
        KpAdd,
        KpEnter,
        LeftShift,
        LeftControl,
        LeftAlt,
        RightShift,
        RightControl,
        RightAlt,
    ]
};

/// Can `k` be bound to a game button?
pub fn bindable(k: KeyCode) -> bool {
    KEYS.contains(&k) && !RESERVED.contains(&k)
}

/// Name used in the settings file (the `KeyCode` variant name).
fn key_name(k: KeyCode) -> String {
    format!("{k:?}")
}

fn parse_key(s: &str) -> Option<KeyCode> {
    KEYS.iter().copied().find(|&k| key_name(k) == s)
}

/// Short upper-case label for the options screen (the game font has 8×8
/// cells and the screen 30 columns).
pub fn key_label(k: KeyCode) -> String {
    use KeyCode::*;
    let s = match k {
        LeftShift => "LSHIFT",
        RightShift => "RSHIFT",
        LeftControl => "LCTRL",
        RightControl => "RCTRL",
        LeftAlt => "LALT",
        RightAlt => "RALT",
        Backspace => "BKSP",
        Apostrophe => "'",
        Comma => ",",
        Period => ".",
        Slash => "/",
        Semicolon => ";",
        Backslash => "\\",
        GraveAccent => "`",
        PageUp => "PGUP",
        PageDown => "PGDN",
        KpEnter => "KPENTER",
        _ => return key_name(k).trim_start_matches("Key").to_uppercase(),
    };
    s.to_owned()
}

impl Settings {
    /// Settings as text.
    pub fn to_text(&self) -> String {
        let mut out = String::from("# islet settings (see README.md)\n");
        let scale = if self.scale == 0 { "auto".to_owned() } else { self.scale.to_string() };
        out += &format!("scale = {scale}\n");
        out += &format!("fullscreen = {}\n", if self.fullscreen { "on" } else { "off" });
        out += &format!("music = {}\nsound = {}\n", self.music, self.sound);
        for ((_, name), keys) in BUTTONS.iter().zip(&self.keys) {
            let names: Vec<String> = keys.iter().flatten().map(|&k| key_name(k)).collect();
            out += &format!("key.{name} = {}\n", names.join(" "));
        }
        out
    }

    /// Read settings text; anything missing or invalid keeps its default.
    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            let step = |v: &str| v.parse::<u8>().ok().filter(|&n| n <= crate::audio::MAX_STEP);
            match name {
                "scale" if value == "auto" => s.scale = 0,
                "scale" => {
                    if let Some(n) = value.parse::<u8>().ok().filter(|&n| n <= MAX_SCALE) {
                        s.scale = n;
                    }
                }
                "fullscreen" => s.fullscreen = value == "on",
                "music" => s.music = step(value).unwrap_or(s.music),
                "sound" => s.sound = step(value).unwrap_or(s.sound),
                _ => {
                    let Some(button) = name.strip_prefix("key.") else { continue };
                    let Some(i) = BUTTONS.iter().position(|(_, n)| *n == button) else {
                        continue;
                    };
                    let mut keys: Binding = [None; 2];
                    for (slot, k) in keys.iter_mut().zip(
                        value.split_whitespace().filter_map(parse_key).filter(|&k| bindable(k)),
                    ) {
                        *slot = Some(k);
                    }
                    s.keys[i] = keys;
                }
            }
        }
        s
    }

    /// Load the stored settings (defaults if there are none).
    pub fn load() -> Settings {
        storage::read(Slot::Settings)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|t| Settings::from_text(&t))
            .unwrap_or_default()
    }

    pub fn store(&self) {
        storage::write(Slot::Settings, self.to_text().as_bytes());
    }

    /// Bind `key` as button `i`'s main key. A key does one thing only, so it
    /// is removed from every other button first.
    pub fn bind(&mut self, i: usize, key: KeyCode) {
        for keys in &mut self.keys {
            for slot in keys.iter_mut() {
                if *slot == Some(key) {
                    *slot = None;
                }
            }
        }
        self.keys[i][0] = Some(key);
    }

    /// The game buttons held on the keyboard, given a "is this key down" test.
    pub fn buttons(&self, down: impl Fn(KeyCode) -> bool) -> Buttons {
        let mut b = Buttons::NONE;
        for ((button, _), keys) in BUTTONS.iter().zip(&self.keys) {
            if keys.iter().flatten().any(|&k| down(k)) {
                b |= *button;
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        let mut s =
            Settings { scale: 3, fullscreen: true, music: 1, sound: 0, ..Default::default() };
        s.bind(4, KeyCode::J);
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text(&Settings::default().to_text()), Settings::default());
    }

    #[test]
    fn broken_text_keeps_defaults() {
        let s = Settings::from_text("scale = 99\nmusic = loud\nkey.a = NoSuchKey\njunk\n");
        assert_eq!(s.scale, 0);
        assert_eq!(s.music, 3);
        assert_eq!(s.keys[4], [None, None], "a named-but-empty binding stays empty");
        assert_eq!(s.keys[0], default_keys()[0]);
    }

    #[test]
    fn binding_moves_a_key() {
        let mut s = Settings::default();
        // Bind W (default: up) to A.
        s.bind(4, KeyCode::W);
        assert_eq!(s.keys[4], [Some(KeyCode::W), Some(KeyCode::Space)]);
        assert_eq!(s.keys[0], [None, Some(KeyCode::Up)]);
        let down = |k| k == KeyCode::W;
        assert_eq!(s.buttons(down), Buttons::A);
    }

    #[test]
    fn reserved_keys_are_not_bindable() {
        assert!(!bindable(KeyCode::Escape));
        assert!(!bindable(KeyCode::F2));
        assert!(bindable(KeyCode::J));
        assert_eq!(key_label(KeyCode::Key5), "5");
        assert_eq!(key_label(KeyCode::LeftShift), "LSHIFT");
    }
}
