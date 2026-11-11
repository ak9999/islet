//! Buttons and per-frame input state.

use core::fmt;
use core::ops::{BitAnd, BitOr, BitOrAssign, Not};

/// A set of buttons held down, one bit per button. The bit order matches the
/// GBA's KEYINPUT register (but 1 = pressed), so the GBA frontend converts
/// with plain bit operations.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Buttons(pub u16);

impl Buttons {
    /// No buttons.
    pub const NONE: Buttons = Buttons(0);
    /// A button (sword / confirm).
    pub const A: Buttons = Buttons(1 << 0);
    /// B button (item / cancel).
    pub const B: Buttons = Buttons(1 << 1);
    /// Select.
    pub const SELECT: Buttons = Buttons(1 << 2);
    /// Start.
    pub const START: Buttons = Buttons(1 << 3);
    /// D-pad right.
    pub const RIGHT: Buttons = Buttons(1 << 4);
    /// D-pad left.
    pub const LEFT: Buttons = Buttons(1 << 5);
    /// D-pad up.
    pub const UP: Buttons = Buttons(1 << 6);
    /// D-pad down.
    pub const DOWN: Buttons = Buttons(1 << 7);
    /// Right shoulder.
    pub const R: Buttons = Buttons(1 << 8);
    /// Left shoulder.
    pub const L: Buttons = Buttons(1 << 9);
    /// Every valid bit.
    pub const ALL: Buttons = Buttons(0x03ff);

    /// Each button with its name, in bit order. Used for replay files.
    pub const NAMED: [(Buttons, &'static str); 10] = [
        (Self::A, "A"),
        (Self::B, "B"),
        (Self::SELECT, "SELECT"),
        (Self::START, "START"),
        (Self::RIGHT, "RIGHT"),
        (Self::LEFT, "LEFT"),
        (Self::UP, "UP"),
        (Self::DOWN, "DOWN"),
        (Self::R, "R"),
        (Self::L, "L"),
    ];

    /// True if every button in `other` is held.
    pub const fn contains(self, other: Buttons) -> bool {
        self.0 & other.0 == other.0
    }

    /// True if any button in `other` is held.
    pub const fn intersects(self, other: Buttons) -> bool {
        self.0 & other.0 != 0
    }

    /// True if nothing is held.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Drops unknown bits and cancels opposite D-pad directions (possible on a
    /// keyboard, impossible on a real D-pad).
    pub const fn sanitized(self) -> Buttons {
        let mut v = self.0 & Self::ALL.0;
        let lr = Self::LEFT.0 | Self::RIGHT.0;
        let ud = Self::UP.0 | Self::DOWN.0;
        if v & lr == lr {
            v &= !lr;
        }
        if v & ud == ud {
            v &= !ud;
        }
        Buttons(v)
    }

    /// D-pad as a direction: x and y are each -1, 0 or +1 (y grows downwards).
    pub const fn dpad(self) -> (i32, i32) {
        let x = self.intersects(Self::RIGHT) as i32 - self.intersects(Self::LEFT) as i32;
        let y = self.intersects(Self::DOWN) as i32 - self.intersects(Self::UP) as i32;
        (x, y)
    }

    /// Parse `"-"` (nothing) or names joined with `+`, e.g. `"UP+RIGHT"`.
    pub fn parse(s: &str) -> Option<Buttons> {
        let s = s.trim();
        if s == "-" {
            return Some(Self::NONE);
        }
        let mut out = Self::NONE;
        for part in s.split('+') {
            let (b, _) = Self::NAMED.iter().find(|(_, n)| n.eq_ignore_ascii_case(part.trim()))?;
            out |= *b;
        }
        Some(out)
    }
}

impl BitOr for Buttons {
    type Output = Buttons;
    fn bitor(self, rhs: Buttons) -> Buttons {
        Buttons(self.0 | rhs.0)
    }
}

impl BitOrAssign for Buttons {
    fn bitor_assign(&mut self, rhs: Buttons) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for Buttons {
    type Output = Buttons;
    fn bitand(self, rhs: Buttons) -> Buttons {
        Buttons(self.0 & rhs.0)
    }
}

impl Not for Buttons {
    type Output = Buttons;
    fn not(self) -> Buttons {
        Buttons(!self.0 & Self::ALL.0)
    }
}

/// Formats as `"-"` or e.g. `"RIGHT+UP"` (the replay file format).
impl fmt::Display for Buttons {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for (b, name) in Self::NAMED {
            if self.contains(b) {
                if !first {
                    f.write_str("+")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        if first {
            f.write_str("-")?;
        }
        Ok(())
    }
}

/// Input as seen by one tick: what is held, and what changed since the
/// previous tick ("edges"). Pressing A should swing the sword once, not every
/// frame it is held; that's what `pressed` is for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Input {
    /// Held this tick.
    pub held: Buttons,
    /// Went down this tick.
    pub pressed: Buttons,
    /// Went up this tick.
    pub released: Buttons,
}

impl Input {
    /// Feed the raw buttons for a new tick.
    pub fn update(&mut self, raw: Buttons) {
        let now = raw.sanitized();
        self.pressed = now & !self.held;
        self.released = self.held & !now;
        self.held = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::string::ToString;

    #[test]
    fn opposite_directions_cancel() {
        let b = (Buttons::LEFT | Buttons::RIGHT | Buttons::UP).sanitized();
        assert_eq!(b, Buttons::UP);
        assert_eq!(b.dpad(), (0, -1));
    }

    #[test]
    fn edges() {
        let mut i = Input::default();
        i.update(Buttons::A);
        assert_eq!(i.pressed, Buttons::A);
        i.update(Buttons::A | Buttons::B);
        assert_eq!(i.pressed, Buttons::B);
        assert_eq!(i.held, Buttons::A | Buttons::B);
        i.update(Buttons::NONE);
        assert_eq!(i.released, Buttons::A | Buttons::B);
    }

    #[test]
    fn text_round_trip() {
        let b = Buttons::UP | Buttons::RIGHT | Buttons::A;
        assert_eq!(b.to_string(), "A+RIGHT+UP");
        assert_eq!(Buttons::parse("A+RIGHT+UP"), Some(b));
        assert_eq!(Buttons::parse("up + right+a"), Some(b));
        assert_eq!(Buttons::parse("-"), Some(Buttons::NONE));
        assert_eq!(Buttons::NONE.to_string(), "-");
        assert_eq!(Buttons::parse("JUMP"), None);
    }
}
