//! Colours in the GBA's native 15-bit format.

/// A colour as the GBA stores it: `0bbbbbgggggrrrrr` (5 bits per channel).
///
/// Using the GBA format everywhere means desktop shows exactly the colours the
/// GBA can display. Desktop expands to 8 bits per channel when drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb15(pub u16);

impl Rgb15 {
    /// Build from 5-bit channels (0..=31). Higher bits are masked off.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        let r = (r & 0x1f) as u16;
        let g = (g & 0x1f) as u16;
        let b = (b & 0x1f) as u16;
        Self(r | (g << 5) | (b << 10))
    }

    /// Build from 8-bit channels, dropping the 3 low bits of each.
    pub const fn from_rgb888(r: u8, g: u8, b: u8) -> Self {
        Self::new(r >> 3, g >> 3, b >> 3)
    }

    /// 5-bit channels `(r, g, b)`.
    pub const fn channels(self) -> (u8, u8, u8) {
        let v = self.0;
        ((v & 0x1f) as u8, ((v >> 5) & 0x1f) as u8, ((v >> 10) & 0x1f) as u8)
    }

    /// Expand to 8-bit channels. `x << 3 | x >> 2` maps 0→0 and 31→255 exactly.
    pub const fn to_rgb888(self) -> (u8, u8, u8) {
        let (r, g, b) = self.channels();
        (expand5(r), expand5(g), expand5(b))
    }
}

/// Colour shown where nothing is drawn (the GBA "backdrop").
pub const BACKDROP: Rgb15 = Rgb15::new(4, 6, 12);

const fn expand5(c: u8) -> u8 {
    (c << 3) | (c >> 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_channels() {
        let c = Rgb15::new(1, 2, 3);
        assert_eq!(c.channels(), (1, 2, 3));
        assert_eq!(c.0, 1 | (2 << 5) | (3 << 10));
    }

    #[test]
    fn expands_to_full_range() {
        assert_eq!(Rgb15::new(0, 0, 0).to_rgb888(), (0, 0, 0));
        assert_eq!(Rgb15::new(31, 31, 31).to_rgb888(), (255, 255, 255));
        assert_eq!(Rgb15::from_rgb888(255, 128, 0).channels(), (31, 16, 0));
    }
}
