//! `assetc compose`: cut curated images out of the vendor packs.
//!
//! The vendor packs are big and not committed; the small curated images in
//! `assets/src/` are. This step records exactly how they were made, so they
//! can be rebuilt (or extended) from the original packs at any time.

use crate::generate::{ImageSource, METATILE};
use crate::image::Image;
use crate::manifest::Compose;
use std::collections::{BTreeMap, BTreeSet};

/// Build every image in `compose.toml`. Returns paths relative to `assets/`.
pub fn compose(
    c: &Compose,
    src: &dyn ImageSource,
) -> Result<BTreeMap<String, Vec<u8>>, Vec<String>> {
    let mut errs = Vec::new();
    let mut cache: BTreeMap<String, Image> = BTreeMap::new();
    let mut out = BTreeMap::new();

    let mut source = |name: &str, errs: &mut Vec<String>| -> Option<Image> {
        if let Some(img) = cache.get(name) {
            return Some(img.clone());
        }
        let Some(path) = c.sources.get(name) else {
            errs.push(format!("unknown source `{name}` (add it to [sources])"));
            return None;
        };
        match src.load(path) {
            Ok(img) => {
                cache.insert(name.to_owned(), img.clone());
                Some(img)
            }
            Err(e) => {
                errs.push(format!("source `{name}`: {e}"));
                None
            }
        }
    };

    for im in &c.image {
        let ctx = &im.out;
        if im.copy.is_some() && !im.cell.is_empty() {
            errs.push(format!(
                "{ctx}: has `cell` entries but is a `copy` image (misplaced cells?)"
            ));
        }
        let result = match (&im.copy, im.grid) {
            (Some((name, x, y, w, h)), None) => {
                source(name, &mut errs).and_then(|img| match img.crop(*x, *y, *w, *h) {
                    Ok(i) => Some(i),
                    Err(e) => {
                        errs.push(format!("{ctx}: {e}"));
                        None
                    }
                })
            }
            (None, Some([cols, rows])) => {
                let size = im.cell_size.unwrap_or(METATILE);
                let mut img = Image::new(cols * size, rows * size);
                let mut seen = BTreeSet::new();
                for cell in &im.cell {
                    let [cx, cy] = cell.pos;
                    if cx >= cols || cy >= rows {
                        errs.push(format!(
                            "{ctx}: cell {:?} is outside the {cols}×{rows} grid",
                            cell.pos
                        ));
                        continue;
                    }
                    if !seen.insert(cell.pos) {
                        errs.push(format!("{ctx}: cell {:?} is defined twice", cell.pos));
                    }
                    for layer in &cell.layers {
                        match parse_layer(layer) {
                            Err(e) => errs.push(format!("{ctx}: layer `{layer}`: {e}")),
                            Ok(l) => {
                                let Some(simg) = source(&l.source, &mut errs) else { continue };
                                match simg.crop(l.rect[0], l.rect[1], l.rect[2], l.rect[3]) {
                                    Ok(mut piece) => {
                                        for _ in 0..l.quarter_turns {
                                            piece = piece.rotate90();
                                        }
                                        if let Some(t) = l.tint {
                                            piece = piece.tinted(t);
                                        }
                                        img.draw_over(
                                            &piece,
                                            cx * size + l.at[0],
                                            cy * size + l.at[1],
                                        );
                                    }
                                    Err(e) => errs.push(format!("{ctx}: layer `{layer}`: {e}")),
                                }
                            }
                        }
                    }
                }
                Some(img)
            }
            _ => {
                errs.push(format!("{ctx}: give exactly one of `copy` or `grid`"));
                None
            }
        };
        if let Some(img) = result {
            out.insert(im.out.clone(), img.encode_png());
        }
    }
    if errs.is_empty() { Ok(out) } else { Err(errs) }
}

/// One parsed layer: a rectangle of a source image, rotated, placed at an
/// offset inside the output cell.
struct Layer {
    source: String,
    rect: [u32; 4],
    at: [u32; 2],
    quarter_turns: u32,
    tint: Option<[u8; 3]>,
}

/// Layer syntax:
/// - `<source> <cell x> <cell y>`: a whole 16×16 cell of the source;
/// - `<source> px <x> <y> <w> <h> [at <dx> <dy>] [rot90|rot180|rot270]
///   [tint RRGGBB]`: any pixel rectangle, optionally rotated clockwise,
///   recoloured (every opaque pixel becomes that colour) and offset.
fn parse_layer(spec: &str) -> Result<Layer, String> {
    let words: Vec<&str> = spec.split_whitespace().collect();
    let num = |w: &str| w.parse::<u32>().map_err(|_| format!("`{w}` is not a number"));
    match words.as_slice() {
        [src, x, y] => {
            let (x, y) = (num(x)?, num(y)?);
            Ok(Layer {
                source: (*src).to_owned(),
                rect: [x * METATILE, y * METATILE, METATILE, METATILE],
                at: [0, 0],
                quarter_turns: 0,
                tint: None,
            })
        }
        [src, "px", x, y, w, h, rest @ ..] => {
            let mut layer = Layer {
                source: (*src).to_owned(),
                rect: [num(x)?, num(y)?, num(w)?, num(h)?],
                at: [0, 0],
                quarter_turns: 0,
                tint: None,
            };
            let mut it = rest.iter();
            while let Some(word) = it.next() {
                match *word {
                    "at" => {
                        let (Some(dx), Some(dy)) = (it.next(), it.next()) else {
                            return Err("`at` needs two numbers".into());
                        };
                        layer.at = [num(dx)?, num(dy)?];
                    }
                    "rot90" => layer.quarter_turns = 1,
                    "rot180" => layer.quarter_turns = 2,
                    "rot270" => layer.quarter_turns = 3,
                    "tint" => {
                        let hex = it.next().ok_or("`tint` needs a colour like f8f0d8")?;
                        let v = u32::from_str_radix(hex, 16)
                            .map_err(|_| format!("bad colour `{hex}`"))?;
                        layer.tint = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
                    }
                    other => return Err(format!("unknown word `{other}`")),
                }
            }
            Ok(layer)
        }
        _ => Err("expected `<source> <cx> <cy>` or `<source> px X Y W H [at DX DY] [rotN]`".into()),
    }
}
