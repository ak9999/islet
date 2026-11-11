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
                let mut img = Image::new(cols * METATILE, rows * METATILE);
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
                        let parts: Vec<&str> = layer.split_whitespace().collect();
                        let parsed = match parts.as_slice() {
                            [name, x, y] => {
                                x.parse::<u32>().ok().zip(y.parse::<u32>().ok()).map(|p| (*name, p))
                            }
                            _ => None,
                        };
                        let Some((name, (sx, sy))) = parsed else {
                            errs.push(format!(
                                "{ctx}: layer `{layer}` should be `<source> <cell x> <cell y>`"
                            ));
                            continue;
                        };
                        let Some(simg) = source(name, &mut errs) else { continue };
                        match simg.crop(sx * METATILE, sy * METATILE, METATILE, METATILE) {
                            Ok(piece) => img.draw_over(&piece, cx * METATILE, cy * METATILE),
                            Err(e) => errs.push(format!("{ctx}: layer `{layer}`: {e}")),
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
