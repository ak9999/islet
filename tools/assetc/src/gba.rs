//! Game Boy Advance graphics rules (PLAN.md §3.6) and palette packing.
//!
//! In 4 bits-per-pixel mode every 8×8 tile picks one of 16 palettes, and
//! each palette has 16 colours, where colour 0 means "transparent". So a tile
//! may use at most 15 visible colours, all from the same palette, and all
//! tiles on screen share at most 16 palettes.

use crate::image::{Image, rgb555};
use std::collections::BTreeSet;

/// Visible colours per palette (colour 0 is transparent).
pub const COLOURS_PER_PALETTE: usize = 15;
/// Palettes available for backgrounds (and, separately, for sprites).
pub const MAX_PALETTES: usize = 16;

/// Sprite shapes the GBA hardware supports.
pub const SPRITE_SHAPES: [[u32; 2]; 12] = [
    [8, 8],
    [16, 16],
    [32, 32],
    [64, 64],
    [16, 8],
    [32, 8],
    [32, 16],
    [64, 32],
    [8, 16],
    [8, 32],
    [16, 32],
    [32, 64],
];

/// The set of opaque 15-bit colours in a rectangle.
pub fn colours_in(img: &Image, x: u32, y: u32, w: u32, h: u32) -> BTreeSet<u16> {
    let mut set = BTreeSet::new();
    for yy in y..y + h {
        for xx in x..x + w {
            let c = img.get(xx, yy);
            if c[3] != 0 {
                set.insert(rgb555(c));
            }
        }
    }
    set
}

/// First pixel whose alpha is neither 0 nor 255 (the GBA can't do partial
/// transparency), if any.
pub fn find_semi_transparent(img: &Image) -> Option<(u32, u32)> {
    (0..img.h)
        .flat_map(|y| (0..img.w).map(move |x| (x, y)))
        .find(|&(x, y)| !matches!(img.get(x, y)[3], 0 | 255))
}

/// Result of palette packing.
#[derive(Debug, PartialEq, Eq)]
pub struct Packing {
    /// The palettes, each a set of ≤15 colours.
    pub palettes: Vec<BTreeSet<u16>>,
    /// For each input set, the palette it was given.
    pub assignment: Vec<usize>,
}

/// Put every colour set into a palette that contains all its colours,
/// using as few palettes as this simple method finds. Deterministic: biggest
/// sets first (ties by input order); each goes into the palette it shares the
/// most colours with that still has room, else a new palette.
pub fn pack_palettes(sets: &[BTreeSet<u16>]) -> Result<Packing, String> {
    if let Some((i, s)) = sets.iter().enumerate().find(|(_, s)| s.len() > COLOURS_PER_PALETTE) {
        return Err(format!("set {i} has {} colours (max {COLOURS_PER_PALETTE})", s.len()));
    }
    let mut order: Vec<usize> = (0..sets.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sets[i].len()), i));

    let mut palettes: Vec<BTreeSet<u16>> = Vec::new();
    let mut assignment = vec![0; sets.len()];
    for i in order {
        let set = &sets[i];
        let best = palettes
            .iter()
            .enumerate()
            .filter(|(_, p)| p.union(set).count() <= COLOURS_PER_PALETTE)
            .max_by_key(|(pi, p)| (p.intersection(set).count(), std::cmp::Reverse(*pi)))
            .map(|(pi, _)| pi);
        let pi = best.unwrap_or_else(|| {
            palettes.push(BTreeSet::new());
            palettes.len() - 1
        });
        palettes[pi].extend(set.iter().copied());
        assignment[i] = pi;
    }
    if palettes.len() > MAX_PALETTES {
        return Err(format!(
            "the tiles need {} palettes of {COLOURS_PER_PALETTE} colours, but the GBA has only \
             {MAX_PALETTES}. Use fewer distinct colours or fewer tiles at once",
            palettes.len()
        ));
    }
    Ok(Packing { palettes, assignment })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(v: &[u16]) -> BTreeSet<u16> {
        v.iter().copied().collect()
    }

    #[test]
    fn shares_palettes_when_possible() {
        let sets = [set(&[1, 2, 3]), set(&[2, 3]), set(&[10, 11])];
        let p = pack_palettes(&sets).unwrap();
        assert_eq!(p.palettes.len(), 1);
        let big: Vec<BTreeSet<u16>> = (0..2).map(|k| (k * 100..k * 100 + 10).collect()).collect();
        let p = pack_palettes(&big).unwrap();
        assert_eq!(p.palettes.len(), 2, "10+10 colours don't fit in one palette");
        assert_ne!(p.assignment[0], p.assignment[1]);
    }

    #[test]
    fn rejects_too_many_palettes() {
        let sets: Vec<BTreeSet<u16>> = (0..17).map(|k| (k * 100..k * 100 + 15).collect()).collect();
        let e = pack_palettes(&sets).unwrap_err();
        assert!(e.contains("17 palettes"), "{e}");
    }

    #[test]
    fn rejects_oversized_set() {
        let sets = [(0..16).collect::<BTreeSet<u16>>()];
        assert!(pack_palettes(&sets).is_err());
    }
}
