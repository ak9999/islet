//! UI tiles (8×8: font, boxes, icons) and dialogue text (M6).

use crate::gba;
use crate::generate::{HEADER, ImageSource, is_const_name};
use crate::image::Image;
use crate::manifest::Manifest;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// Characters per line in the dialogue box.
pub const TEXT_COLS: usize = 26;
/// Lines per page in the dialogue box.
pub const TEXT_LINES: usize = 3;

/// One 8×8 UI tile.
pub(crate) struct UiTile {
    /// Constant name if this tile starts a named run.
    pub(crate) name: Option<String>,
    /// Already snapped to GBA colours.
    pub(crate) img: Image,
}

/// Load and validate the UI tile set (empty if the manifest has none).
pub(crate) fn load_ui(m: &Manifest, src: &dyn ImageSource, errs: &mut Vec<String>) -> Vec<UiTile> {
    let Some(set) = &m.uiset else { return Vec::new() };
    let ctx = format!("uiset ({})", set.image);
    let img = match src.load(&set.image) {
        Ok(i) => i,
        Err(e) => {
            errs.push(format!("{ctx}: {e}"));
            return Vec::new();
        }
    };
    if img.w % 8 != 0 || img.h % 8 != 0 {
        errs.push(format!("{ctx}: size {}×{} is not a multiple of 8", img.w, img.h));
        return Vec::new();
    }
    if let Some((x, y)) = gba::find_semi_transparent(&img) {
        errs.push(format!("{ctx}: pixel ({x},{y}) is semi-transparent"));
    }
    let cols = img.w / 8;
    let cells = cols * (img.h / 8);
    let mut tiles = Vec::new();
    let mut names = BTreeSet::new();
    for def in &set.tiles {
        let count = def.count.unwrap_or(1);
        if def.name != "_" && (!is_const_name(&def.name) || !names.insert(def.name.clone())) {
            errs.push(format!("{ctx}: name `{}` must be UPPER_SNAKE_CASE and unique", def.name));
        }
        for k in 0..count {
            let i = tiles.len() as u32;
            if i >= cells {
                errs.push(format!("{ctx}: `{}` runs past the end of the image", def.name));
                return tiles;
            }
            let (x, y) = ((i % cols) * 8, (i / cols) * 8);
            let cell = img.crop(x, y, 8, 8).unwrap_or_else(|_| Image::new(8, 8));
            let n = gba::colours_in(&cell, 0, 0, 8, 8).len();
            if n > gba::COLOURS_PER_PALETTE {
                errs.push(format!(
                    "{ctx}: tile {i} ({}) has {n} colours; the GBA allows 15",
                    def.name
                ));
            }
            let name = (k == 0 && def.name != "_").then(|| def.name.clone());
            tiles.push(UiTile { name, img: cell.to_gba_colours() });
        }
    }
    if tiles.len() > 256 {
        errs.push(format!("{ctx}: at most 256 UI tiles (ids are u8)"));
    }
    tiles
}

/// Word-wrap dialogue text into pages for the 26×3 dialogue box. A blank
/// line forces a new page. Result: lines joined by `\n`, pages by `\x0c`.
pub fn wrap_text(text: &str) -> Result<String, String> {
    if let Some(c) = text.chars().find(|c| !(c.is_ascii_graphic() || *c == ' ' || *c == '\n')) {
        return Err(format!("text can only use plain ASCII characters, found {c:?}"));
    }
    let mut pages: Vec<Vec<String>> = Vec::new();
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in para.split_whitespace() {
            if word.len() > TEXT_COLS {
                return Err(format!("word `{word}` is longer than {TEXT_COLS} characters"));
            }
            if !line.is_empty() && line.len() + 1 + word.len() > TEXT_COLS {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
        for chunk in lines.chunks(TEXT_LINES) {
            pages.push(chunk.to_vec());
        }
    }
    if pages.is_empty() {
        return Err("text is empty".into());
    }
    Ok(pages.iter().map(|p| p.join("\n")).collect::<Vec<_>>().join("\x0c"))
}

pub(crate) fn gen_ui_rs(ui: &[UiTile]) -> String {
    let mut s = format!("//! {HEADER}\n//!\n//! UI tile ids (`u8`): font, box pieces, icons.\n\n");
    let _ = writeln!(s, "/// Number of UI tiles.");
    let _ = writeln!(s, "pub const COUNT: usize = {};\n", ui.len());
    for (i, t) in ui.iter().enumerate() {
        if let Some(n) = &t.name {
            let _ = writeln!(s, "pub const {n}: u8 = {i};");
        }
    }
    s
}

pub(crate) fn gen_text_rs(texts: &[String], messages: &[&String]) -> String {
    let mut s = format!(
        "//! {HEADER}\n//!\n//! Dialogue text, already word-wrapped: lines end with `\\n`, pages\n\
         //! with `\\x0c` ({TEXT_COLS} columns, {TEXT_LINES} lines per page).\n\n"
    );
    let _ = writeln!(s, "/// Number of texts.");
    let _ = writeln!(s, "pub const COUNT: usize = {};\n", texts.len());
    let _ = writeln!(s, "/// Characters per line in the dialogue box.");
    let _ = writeln!(s, "pub const COLS: usize = {TEXT_COLS};");
    let _ = writeln!(s, "/// Lines per page.");
    let _ = writeln!(s, "pub const LINES: usize = {TEXT_LINES};\n");
    for (i, name) in messages.iter().enumerate() {
        let _ = writeln!(s, "pub const MSG_{name}: u16 = {i};");
    }
    let _ = writeln!(s, "\n/// Texts by id (`MSG_*`, and `Thing::a` of NPCs and signs).");
    let _ = writeln!(s, "pub static TEXTS: [&str; COUNT] = [");
    for t in texts {
        let _ = writeln!(s, "    {t:?},");
    }
    s.push_str("];\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_words_and_pages() {
        let w =
            wrap_text("Hello there, traveller! The island is small but full of secrets.").unwrap();
        for page in w.split('\x0c') {
            assert!(page.lines().count() <= TEXT_LINES);
            assert!(page.lines().all(|l| l.len() <= TEXT_COLS), "{page:?}");
        }
        assert_eq!(wrap_text("One.\n\nTwo.").unwrap(), "One.\x0cTwo.");
        assert!(wrap_text("café").is_err());
        assert!(wrap_text("").is_err());
    }
}
