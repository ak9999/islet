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
    /// 8×8 UI tiles (font, box, icons).
    #[serde(default)]
    pub uiset: Option<UiSet>,
    /// Fixed messages (item gets etc.): NAME → text. Become
    /// `game_data::text::MSG_<NAME>`.
    #[serde(default)]
    pub messages: BTreeMap<String, String>,
    /// Sound effects, in id order.
    #[serde(default)]
    pub sound: Vec<SoundDef>,
    /// Music tracks, in id order (ids start at 1; 0 = silence).
    #[serde(default)]
    pub music: Vec<MusicDef>,
}

/// A sound effect.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct SoundDef {
    /// Constant name.
    pub name: String,
    /// `.wav` path relative to `assets/`.
    pub file: String,
}

/// A music track.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct MusicDef {
    /// Constant name.
    pub name: String,
    /// `.ogg` or `.wav` path relative to `assets/`.
    pub file: String,
    /// Keep at most this many seconds on the GBA (default 60).
    #[serde(default)]
    pub gba_seconds: Option<u32>,
}

/// The UI tile image: 8×8 cells, numbered row by row from 0.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct UiSet {
    /// Image path relative to `assets/`.
    pub image: String,
    /// Names in id order; `count` covers a run of tiles (e.g. the font).
    pub tiles: Vec<UiTileDef>,
}

/// One named UI tile or run of tiles.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct UiTileDef {
    /// Constant name for the first tile; `_` skips.
    pub name: String,
    /// Number of consecutive tiles (default 1).
    #[serde(default)]
    pub count: Option<u32>,
}

/// A Tiled map file.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct MapDef {
    /// Constant name, UPPER_SNAKE_CASE.
    pub name: String,
    /// `.tmj` path relative to `assets/`.
    pub file: String,
    /// Music played on this map (a `[[music]]` name).
    #[serde(default)]
    pub music: Option<String>,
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
    /// A hole: the player falls in.
    #[serde(default)]
    pub pit: bool,
    /// The grapple can latch onto it.
    #[serde(default)]
    pub hook: bool,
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
    #[serde(default)]
    pub image: Vec<ComposeImage>,
    /// Files copied as they are (audio).
    #[serde(default)]
    pub file: Vec<ComposeFile>,
}

/// A file copied unchanged from the vendor packs into `assets/src`.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct ComposeFile {
    /// Output path relative to `assets/`.
    pub out: String,
    /// Source path relative to `assets/`.
    pub from: String,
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
    /// Or: a grid of `[columns, rows]` cells…
    #[serde(default)]
    pub grid: Option<[u32; 2]>,
    /// Cell size in pixels for `grid` (default 16; 8 for UI tiles).
    #[serde(default)]
    pub cell_size: Option<u32>,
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
