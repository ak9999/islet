//! `assets/manifest.toml` and `assets/compose.toml` file formats.
//!
//! `serde` + `toml` turn the text into these structs automatically
//! (`#[derive(Deserialize)]`). `deny_unknown_fields` makes typos an error
//! instead of being silently ignored.

use serde::Deserialize;
use std::collections::BTreeMap;

/// The asset manifest: everything the game uses, with stable names.
#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Background tilesets (16×16 metatiles).
    #[serde(default)]
    pub tileset: Vec<Tileset>,
    /// Sprite sheets.
    #[serde(default)]
    pub sprite: Vec<Sprite>,
    /// Tiled maps, in id order.
    #[serde(default)]
    pub map: Vec<MapDef>,
    /// Where a new game starts: `[map name, spawn name]`.
    #[serde(default)]
    pub start: Option<[String; 2]>,
}

/// A Tiled map file.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct MapDef {
    /// Constant name, UPPER_SNAKE_CASE.
    pub name: String,
    /// `.tmj` path relative to `assets/`.
    pub file: String,
}

/// A tileset image cut into 16×16 metatiles, numbered row by row.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tileset {
    /// Tileset name (for messages and Tiled, M3).
    pub name: String,
    /// Image path relative to `assets/`.
    pub image: String,
    /// One entry per cell, in row-major order. Cells after the list are
    /// unused. Use name `"_"` to skip a cell in the middle.
    pub tiles: Vec<TileDef>,
}

/// Properties of one metatile.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct TileDef {
    /// Constant name, UPPER_SNAKE_CASE, unique across tilesets. `_` = unused.
    pub name: String,
    /// Blocks movement.
    #[serde(default)]
    pub solid: bool,
}

/// A sprite sheet: frames of equal size, numbered row by row.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Sprite {
    /// Constant name, UPPER_SNAKE_CASE.
    pub name: String,
    /// Image path relative to `assets/`.
    pub image: String,
    /// Frame `[width, height]`. Must be a GBA sprite shape.
    pub frame: [u32; 2],
    /// Sprites with the same palette name share one 16-colour GBA palette.
    /// Defaults to the sprite's own name.
    #[serde(default)]
    pub palette: Option<String>,
    /// Animations, in the order their ids are assigned.
    #[serde(default)]
    pub anim: Vec<AnimDef>,
}

/// One animation: a list of frame indices shown for `ticks` ticks each.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct AnimDef {
    /// Name; the generated constant is `<SPRITE>_<NAME>`.
    pub name: String,
    /// Frame indices into the sheet.
    pub frames: Vec<u32>,
    /// Ticks (1/60 s) per frame, 1..=255.
    pub ticks: u32,
}

/// `assets/compose.toml`: how curated images in `assets/src` are cut out of
/// the vendor packs.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Compose {
    /// Short name → image path relative to `assets/`.
    pub sources: BTreeMap<String, String>,
    /// Images to produce.
    pub image: Vec<ComposeImage>,
}

/// One output image.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ComposeImage {
    /// Output path relative to `assets/`.
    pub out: String,
    /// Copy a rectangle `[source, x, y, w, h]` (pixels) as the whole image.
    #[serde(default)]
    pub copy: Option<(String, u32, u32, u32, u32)>,
    /// Or: a grid of `[columns, rows]` 16×16 cells…
    #[serde(default)]
    pub grid: Option<[u32; 2]>,
    /// …filled from these cells.
    #[serde(default)]
    pub cell: Vec<ComposeCell>,
}

/// One 16×16 output cell built from layers.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ComposeCell {
    /// `[column, row]` in the output grid.
    pub pos: [u32; 2],
    /// Layers drawn bottom to top, each `"<source> <cell x> <cell y>"`
    /// (coordinates in 16 px cells of the source image).
    pub layers: Vec<String>,
    /// Optional note (e.g. the name the manifest gives this cell).
    #[serde(default)]
    pub note: Option<String>,
}
