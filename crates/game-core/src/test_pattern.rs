//! The M0 test screen: proves every frontend can draw core-defined data at the
//! right resolution and scale. It is a list of solid rectangles so frontends
//! can draw it cheaply (no per-pixel work).

use crate::{HUD_H, Rgb15, SCREEN_H, SCREEN_W};

/// A filled rectangle in logical (240×160) pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    /// Left edge.
    pub x: u16,
    /// Top edge.
    pub y: u16,
    /// Width.
    pub w: u16,
    /// Height.
    pub h: u16,
    /// Fill colour.
    pub color: Rgb15,
}

/// Colour used to clear the screen before drawing the pattern. The GBA
/// frontend shows this as its backdrop colour.
pub const BACKDROP: Rgb15 = Rgb15::new(4, 6, 12);

const BAR_COUNT: u16 = 8;
const BAR_W: u16 = SCREEN_W / BAR_COUNT; // 30 px
const BAR_COLORS: [Rgb15; BAR_COUNT as usize] = [
    Rgb15::new(31, 31, 31), // white
    Rgb15::new(31, 31, 0),  // yellow
    Rgb15::new(0, 31, 31),  // cyan
    Rgb15::new(0, 31, 0),   // green
    Rgb15::new(31, 0, 31),  // magenta
    Rgb15::new(31, 0, 0),   // red
    Rgb15::new(0, 0, 31),   // blue
    Rgb15::new(0, 0, 0),    // black
];

/// Number of rectangles in [`RECTS`].
pub const RECT_COUNT: usize = BAR_COUNT as usize + 3;

/// The test pattern: a HUD strip, eight colour bars over the playfield, and a
/// 16×16 marker in the bottom-right corner (checks nothing is cropped).
pub const RECTS: [Rect; RECT_COUNT] = build();

const fn build() -> [Rect; RECT_COUNT] {
    let empty = Rect { x: 0, y: 0, w: 0, h: 0, color: BACKDROP };
    let mut out = [empty; RECT_COUNT];
    // HUD strip.
    out[0] = Rect { x: 0, y: 0, w: SCREEN_W, h: HUD_H, color: Rgb15::new(8, 4, 2) };
    // A 16×8 block in the HUD's left corner (checks top-left alignment).
    out[1] = Rect { x: 0, y: 0, w: 16, h: 8, color: Rgb15::new(31, 20, 0) };
    // `while` instead of `for`: `for` loops aren't allowed in `const fn` yet.
    let mut i = 0;
    while i < BAR_COUNT {
        out[2 + i as usize] = Rect {
            x: i * BAR_W,
            y: HUD_H,
            w: BAR_W,
            h: SCREEN_H - HUD_H - 16,
            color: BAR_COLORS[i as usize],
        };
        i += 1;
    }
    out[RECT_COUNT - 1] =
        Rect { x: SCREEN_W - 16, y: SCREEN_H - 16, w: 16, h: 16, color: Rgb15::new(31, 31, 31) };
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rects_fit_on_screen() {
        for r in RECTS {
            assert!(r.w > 0 && r.h > 0, "{r:?}");
            assert!(r.x + r.w <= SCREEN_W && r.y + r.h <= SCREEN_H, "{r:?}");
        }
    }
}
