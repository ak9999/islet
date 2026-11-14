//! The UI layer (M6): a 30×20 grid of 8×8 UI tiles drawn over the game,
//! like the GBA's text background. The core fills it every tick (HUD,
//! dialogue box, menus, title, game over); frontends just draw the tiles.

use game_data::ui as tiles;

/// UI grid width in cells (240 / 8).
pub const UI_W: i32 = 30;
/// UI grid height in cells (160 / 8).
pub const UI_H: i32 = 20;
/// Number of cells.
pub const UI_CELLS: usize = (UI_W * UI_H) as usize;

/// The UI grid. Cell value = UI tile id (`game_data::ui::*`); 0 = empty.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct UiLayer {
    /// Row-major cells.
    pub cells: [u8; UI_CELLS],
}

impl Default for UiLayer {
    fn default() -> Self {
        UiLayer { cells: [tiles::EMPTY; UI_CELLS] }
    }
}

impl UiLayer {
    /// Empty everything.
    pub fn clear(&mut self) {
        self.cells = [tiles::EMPTY; UI_CELLS];
    }

    /// Set one cell (ignored off-grid).
    pub fn put(&mut self, x: i32, y: i32, id: u8) {
        if (0..UI_W).contains(&x) && (0..UI_H).contains(&y) {
            self.cells[(y * UI_W + x) as usize] = id;
        }
    }

    /// One character (printable ASCII; anything else shows `?`).
    pub fn char(&mut self, x: i32, y: i32, c: u8) {
        let c = if (32..127).contains(&c) { c } else { b'?' };
        self.put(x, y, tiles::FONT + (c - 32));
    }

    /// Text on one line. Returns the column after the last character.
    pub fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
        let mut cx = x;
        for &c in s.as_bytes() {
            self.char(cx, y, c);
            cx += 1;
        }
        cx
    }

    /// Text centred on the screen.
    pub fn text_centred(&mut self, y: i32, s: &str) {
        self.text((UI_W - s.len() as i32) >> 1, y, s);
    }

    /// A number with exactly `digits` digits (zero-padded), without
    /// division (the GBA has no divide instruction).
    pub fn number(&mut self, x: i32, y: i32, mut n: u16, digits: u32) {
        for (cx, d) in (x..).zip((0..digits).rev()) {
            let unit = 10u16.saturating_pow(d);
            let mut digit = 0u8;
            while n >= unit && digit < 9 {
                n -= unit;
                digit += 1;
            }
            self.char(cx, y, b'0' + digit);
        }
    }

    /// A 16×16 icon stored as 4 consecutive tiles (TL, TR, BL, BR).
    pub fn icon(&mut self, x: i32, y: i32, first: u8) {
        self.put(x, y, first);
        self.put(x + 1, y, first + 1);
        self.put(x, y + 1, first + 2);
        self.put(x + 1, y + 1, first + 3);
    }

    /// A framed box, filled.
    pub fn boxed(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                let top = yy == y;
                let bottom = yy == y + h - 1;
                let left = xx == x;
                let right = xx == x + w - 1;
                let id = match (top, bottom, left, right) {
                    (true, _, true, _) => tiles::BOX_TL,
                    (true, _, _, true) => tiles::BOX_TR,
                    (true, ..) => tiles::BOX_T,
                    (_, true, true, _) => tiles::BOX_BL,
                    (_, true, _, true) => tiles::BOX_BR,
                    (_, true, ..) => tiles::BOX_B,
                    (_, _, true, _) => tiles::BOX_L,
                    (_, _, _, true) => tiles::BOX_R,
                    _ => tiles::BOX_FILL,
                };
                self.put(xx, yy, id);
            }
        }
    }

    /// Fill a rectangle with one tile.
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, id: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, id);
            }
        }
    }

    /// Read a cell (for tests).
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if (0..UI_W).contains(&x) && (0..UI_H).contains(&y) {
            self.cells[(y * UI_W + x) as usize]
        } else {
            tiles::EMPTY
        }
    }

    /// The text on row `y` as a string, for tests: font tiles become their
    /// characters, anything else a space.
    pub fn row_text(&self, y: i32, out: &mut [u8; UI_W as usize]) {
        for x in 0..UI_W {
            let id = self.get(x, y);
            out[x as usize] = if (tiles::FONT..tiles::FONT + 95).contains(&id) {
                id - tiles::FONT + 32
            } else {
                b' '
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_numbers() {
        let mut ui = UiLayer::default();
        ui.text(0, 0, "Hi!");
        ui.number(5, 0, 42, 3);
        let mut row = [0u8; UI_W as usize];
        ui.row_text(0, &mut row);
        assert_eq!(&row[..8], b"Hi!  042");
    }
}
