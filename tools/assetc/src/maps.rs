//! Tiled maps (`.tmj`) → room, warp and spawn tables (PLAN.md §5.2, M3).
//!
//! Layer conventions (see docs/DESIGN.md "Tiled workflow"):
//! - `ground` (tile layer, required): the metatile in every cell.
//! - `detail` (tile layer, optional): a non-empty cell *replaces* the ground
//!   tile there, so decoration can be painted without erasing the ground.
//! - `collision` (tile layer, optional, `collision` tileset): forces a cell
//!   solid or walkable, overriding the tile's own flag.
//! - `entities` (object layer, optional): spawns, warps and things.
//!
//! A map is a grid of 15×9-tile rooms; its size must be a whole number of rooms.

use crate::generate::ImageSource;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Room size in tiles (matches game-core).
pub const ROOM_W: u32 = 15;
/// Room height in tiles.
pub const ROOM_H: u32 = 9;

/// Tiled stores flip/rotation in the top bits of a tile id.
const FLIP_BITS: u32 = 0xF000_0000;

/// Ids in the editor-only `collision` tileset (local tile index).
pub const COLLISION_SOLID: u32 = 0;
/// Forces a cell walkable.
pub const COLLISION_WALKABLE: u32 = 1;

#[derive(Deserialize)]
struct Tmj {
    width: u32,
    height: u32,
    tilewidth: u32,
    tileheight: u32,
    #[serde(default)]
    infinite: bool,
    tilesets: Vec<TmjTileset>,
    layers: Vec<TmjLayer>,
}

#[derive(Deserialize)]
struct TmjTileset {
    firstgid: u32,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Deserialize)]
struct TmjLayer {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    data: Option<serde_json::Value>,
    #[serde(default)]
    objects: Vec<TmjObject>,
}

#[derive(Deserialize)]
struct TmjObject {
    #[serde(default)]
    name: String,
    /// Object class. Tiled ≥1.9 writes it as `type` in JSON.
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    class: String,
    x: f64,
    y: f64,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    properties: Vec<TmjProperty>,
}

#[derive(Deserialize)]
struct TmjProperty {
    name: String,
    value: serde_json::Value,
}

/// Global tile ids and flags the map compiler needs from the tilesets.
pub struct TileInfo {
    /// Tileset name → (first global id, cell count).
    pub tilesets: BTreeMap<String, (u32, u32)>,
    /// Per global id: named (used) in the manifest?
    pub used: Vec<bool>,
    /// Per global id: flags (bit 0 solid, bit 1 pit, bit 2 hook).
    pub flags: Vec<u8>,
}

/// One compiled room.
pub struct RoomOut {
    /// Metatile ids, row by row.
    pub tiles: Vec<u8>,
    /// Flags per cell (tile flags with collision overrides applied).
    pub flags: Vec<u8>,
}

/// A spawn point (where the player appears).
pub struct SpawnOut {
    /// Constant name part, e.g. `START`.
    pub name: String,
    /// Room index (row-major).
    pub room: u32,
    /// Sprite top-left in room pixels.
    pub x: u32,
    /// Sprite top-left in room pixels.
    pub y: u32,
    /// 0 down, 1 up, 2 left, 3 right.
    pub facing: u8,
}

/// A warp rectangle that sends the player to another map's spawn.
pub struct WarpOut {
    /// Room index.
    pub room: u32,
    /// Rectangle in room pixels.
    pub rect: [u32; 4],
    /// Target map name (resolved to an id later).
    pub map: String,
    /// Target spawn name.
    pub spawn: String,
}

/// A generic placed thing (enemies, NPCs, chests, … in later milestones).
pub struct ThingOut {
    /// Room index.
    pub room: u32,
    /// Position in room pixels (top-left).
    pub x: u32,
    /// Position in room pixels (top-left).
    pub y: u32,
    /// Object type as written in Tiled.
    pub kind: String,
    /// Object name.
    pub name: String,
    /// Custom properties as strings.
    pub props: BTreeMap<String, String>,
}

/// One compiled map.
pub struct MapOut {
    /// Constant name (from the manifest).
    pub name: String,
    /// Width in rooms.
    pub rooms_w: u32,
    /// Height in rooms.
    pub rooms_h: u32,
    /// Rooms, row by row.
    pub rooms: Vec<RoomOut>,
    /// Spawn points.
    pub spawns: Vec<SpawnOut>,
    /// Warps.
    pub warps: Vec<WarpOut>,
    /// Other placed things.
    pub things: Vec<ThingOut>,
}

/// Object types the game understands. Unknown types are errors, so typos
/// in Tiled are caught at build time.
pub const KNOWN_THINGS: &[&str] =
    &["enemy", "npc", "sign", "chest", "key_door", "shutter", "switch", "block"];

/// How many persistence flags a thing needs (chests, locked doors, bosses).
pub fn flags_needed(t: &ThingOut) -> u16 {
    match t.kind.as_str() {
        "chest" | "key_door" => 1,
        "enemy" => match t.props.get("type").map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("frog") => 1,
            Some("cyclops") => 2,
            _ => 0,
        },
        _ => 0,
    }
}

/// `(kind, a, b)` for a thing, matching `game_data::things`. `text_id` is
/// the id of the thing's `text` property (for NPCs and signs); `flag` its
/// first persistence flag (see `flags_needed`).
pub fn thing_code(t: &ThingOut, text_id: u16, flag: u16) -> Result<(u8, u16, u16), String> {
    let text = || -> Result<(), String> {
        let txt = t.props.get("text").ok_or("needs a `text` property")?;
        crate::ui_text::wrap_text(txt).map(|_| ())
    };
    match t.kind.as_str() {
        "npc" => {
            text()?;
            let sprite = t.props.get("sprite").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            let b = match sprite.as_str() {
                "oldman" => 0,
                "woman" => 1,
                "villager" => 2,
                _ => {
                    return Err(format!(
                        "npc `sprite` must be oldman, woman or villager, not `{sprite}`"
                    ));
                }
            };
            Ok((2, text_id, b))
        }
        "sign" => {
            text()?;
            Ok((3, text_id, 0))
        }
        "enemy" => {
            let ty = t.props.get("type").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            let a = match ty.as_str() {
                "slime" => 0,
                "beast" => 1,
                "octopus" => 2,
                "frog" => 3,
                "cyclops" => 4,
                _ => {
                    return Err(format!(
                        "enemy `type` must be slime, beast, octopus, frog or cyclops, not `{ty}`"
                    ));
                }
            };
            Ok((1, a, if a >= 3 { flag } else { 0 }))
        }
        "chest" => {
            let c = t.props.get("contents").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            let a = match c.as_str() {
                "key" => 0,
                "grapple" => 1,
                "heart" => 2,
                "gems" => 3,
                _ => {
                    return Err(format!(
                        "chest `contents` must be key, grapple, heart or gems, not `{c}`"
                    ));
                }
            };
            Ok((4, a, flag))
        }
        "key_door" => Ok((5, 0, flag)),
        "shutter" => {
            let m = t.props.get("mode").map(|s| s.to_ascii_lowercase()).unwrap_or_default();
            let a = match m.as_str() {
                "switch" => 0,
                "clear" => 1,
                "oneway" => 2,
                _ => {
                    return Err(format!(
                        "shutter `mode` must be switch, clear or oneway, not `{m}`"
                    ));
                }
            };
            Ok((6, a, 0))
        }
        "switch" => Ok((7, 0, 0)),
        "block" => Ok((8, 0, 0)),
        other => Err(format!("unknown thing `{other}`")),
    }
}

fn prop_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn facing_of(s: &str) -> Option<u8> {
    match s.to_ascii_lowercase().as_str() {
        "" | "down" => Some(0),
        "up" => Some(1),
        "left" => Some(2),
        "right" => Some(3),
        _ => None,
    }
}

fn whole(v: f64) -> Option<u32> {
    (v >= 0.0 && v.fract() == 0.0 && v < 1e6).then_some(v as u32)
}

/// Compile one `.tmj` file.
pub fn compile_map(
    name: &str,
    file: &str,
    src: &dyn ImageSource,
    info: &TileInfo,
    errs: &mut Vec<String>,
) -> Option<MapOut> {
    let ctx = format!("map `{name}` ({file})");
    let text = match src.load_text(file) {
        Ok(t) => t,
        Err(e) => {
            errs.push(format!("{ctx}: {e}"));
            return None;
        }
    };
    let tmj: Tmj = match serde_json::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            errs.push(format!("{ctx}: not a valid Tiled JSON map: {e}"));
            return None;
        }
    };
    let start = errs.len();
    if tmj.infinite {
        errs.push(format!("{ctx}: infinite maps are not supported"));
    }
    if tmj.tilewidth != 16 || tmj.tileheight != 16 {
        errs.push(format!("{ctx}: tiles must be 16×16"));
    }
    if tmj.width == 0
        || tmj.height == 0
        || !tmj.width.is_multiple_of(ROOM_W)
        || !tmj.height.is_multiple_of(ROOM_H)
    {
        errs.push(format!(
            "{ctx}: size {}×{} tiles is not a whole number of 15×9 rooms",
            tmj.width, tmj.height
        ));
    }
    if errs.len() > start {
        return None;
    }
    let (w, h) = (tmj.width, tmj.height);
    let (rooms_w, rooms_h) = (w / ROOM_W, h / ROOM_H);

    // Resolve each Tiled tileset to (firstgid, our base id or collision).
    enum Ts {
        Tiles(u32, u32),
        Collision,
    }
    let mut sets: Vec<(u32, Ts)> = Vec::new();
    for ts in &tmj.tilesets {
        let Some(source) = &ts.source else {
            errs.push(format!("{ctx}: embedded tilesets are not supported; use the .tsj files"));
            continue;
        };
        let stem = std::path::Path::new(source)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if stem == "collision" {
            sets.push((ts.firstgid, Ts::Collision));
        } else if let Some(&(base, count)) = info.tilesets.get(&stem) {
            sets.push((ts.firstgid, Ts::Tiles(base, count)));
        } else {
            errs.push(format!("{ctx}: tileset `{source}` is not in the manifest"));
        }
    }
    sets.sort_by_key(|(first, _)| std::cmp::Reverse(*first));
    // gid → (Some(global id), None) or (None, Some(collision local id)).
    let resolve = |gid: u32| -> Result<(Option<u32>, Option<u32>), String> {
        if gid & FLIP_BITS != 0 {
            return Err("flipped or rotated tiles are not supported".into());
        }
        let (first, ts) =
            sets.iter().find(|(f, _)| gid >= *f).ok_or_else(|| format!("unknown tile id {gid}"))?;
        let local = gid - first;
        match ts {
            Ts::Tiles(base, count) if local < *count => {
                let id = base + local;
                if info.used.get(id as usize) == Some(&true) {
                    Ok((Some(id), None))
                } else {
                    Err(format!("uses unused tileset cell {local}"))
                }
            }
            Ts::Tiles(..) => Err(format!("tile id {gid} is past the end of its tileset")),
            Ts::Collision if local <= COLLISION_WALKABLE => Ok((None, Some(local))),
            Ts::Collision => Err(format!("unknown collision tile {local}")),
        }
    };

    let n = (w * h) as usize;
    let mut ground: Vec<Option<u32>> = vec![None; n];
    let mut collision: Vec<Option<u32>> = vec![None; n];
    let mut objects: Vec<&TmjObject> = Vec::new();
    let mut have_ground = false;
    for layer in &tmj.layers {
        let lname = layer.name.to_ascii_lowercase();
        match (lname.as_str(), layer.kind.as_str()) {
            ("ground" | "detail" | "collision", "tilelayer") => {
                let data: Vec<u32> =
                    match layer.data.as_ref().map(|d| serde_json::from_value(d.clone())) {
                        Some(Ok(d)) => d,
                        _ => {
                            errs.push(format!(
                                "{ctx}: layer `{}` must use CSV/array tile data (Map Properties → \
                             Tile Layer Format: CSV)",
                                layer.name
                            ));
                            continue;
                        }
                    };
                if data.len() != n {
                    errs.push(format!(
                        "{ctx}: layer `{}` has {} cells, expected {n}",
                        layer.name,
                        data.len()
                    ));
                    continue;
                }
                have_ground |= lname == "ground";
                for (i, &gid) in data.iter().enumerate() {
                    if gid == 0 {
                        continue;
                    }
                    let (tx, ty) = (i as u32 % w, i as u32 / w);
                    match resolve(gid) {
                        Ok((Some(id), None)) if lname != "collision" => ground[i] = Some(id),
                        Ok((None, Some(c))) if lname == "collision" => collision[i] = Some(c),
                        Ok(_) => errs.push(format!(
                            "{ctx}: layer `{}` tile ({tx},{ty}): wrong tileset for this layer",
                            layer.name
                        )),
                        Err(e) => errs
                            .push(format!("{ctx}: layer `{}` tile ({tx},{ty}): {e}", layer.name)),
                    }
                }
            }
            ("entities", "objectgroup") => objects.extend(layer.objects.iter()),
            _ => errs.push(format!(
                "{ctx}: unexpected layer `{}` ({}); allowed: ground, detail, collision \
                 (tile layers) and entities (object layer)",
                layer.name, layer.kind
            )),
        }
    }
    if !have_ground {
        errs.push(format!("{ctx}: needs a tile layer named `ground`"));
    }

    // Split into rooms.
    let mut rooms = Vec::new();
    for ry in 0..rooms_h {
        for rx in 0..rooms_w {
            let mut tiles = Vec::with_capacity((ROOM_W * ROOM_H) as usize);
            let mut flags = Vec::with_capacity((ROOM_W * ROOM_H) as usize);
            for y in 0..ROOM_H {
                for x in 0..ROOM_W {
                    let (gx, gy) = (rx * ROOM_W + x, ry * ROOM_H + y);
                    let i = (gy * w + gx) as usize;
                    let id = match ground[i] {
                        Some(id) => id,
                        None => {
                            if have_ground {
                                errs.push(format!("{ctx}: cell ({gx},{gy}) has no ground tile"));
                            }
                            0
                        }
                    };
                    let mut f = info.flags.get(id as usize).copied().unwrap_or(1);
                    match collision[i] {
                        Some(COLLISION_SOLID) => f |= 1,
                        Some(_) => f &= !1,
                        None => {}
                    }
                    tiles.push(id as u8);
                    flags.push(f);
                }
            }
            rooms.push(RoomOut { tiles, flags });
        }
    }

    // Objects.
    let mut spawns = Vec::new();
    let mut warps = Vec::new();
    let mut things = Vec::new();
    let mut spawn_names = BTreeSet::new();
    for o in objects {
        let kind = if o.kind.is_empty() {
            o.class.to_ascii_lowercase()
        } else {
            o.kind.to_ascii_lowercase()
        };
        let props: BTreeMap<String, String> = o
            .properties
            .iter()
            .map(|p| (p.name.to_ascii_lowercase(), prop_string(&p.value)))
            .collect();
        let octx = format!("{ctx}: object `{}` ({kind}) at ({}, {})", o.name, o.x, o.y);
        let (Some(px), Some(py)) = (whole(o.x), whole(o.y)) else {
            errs.push(format!("{octx}: position must be whole pixels (enable snapping)"));
            continue;
        };
        if px >= w * 16 || py >= h * 16 {
            errs.push(format!("{octx}: outside the map"));
            continue;
        }
        let room = (py / (ROOM_H * 16)) * rooms_w + px / (ROOM_W * 16);
        let (lx, ly) = (px % (ROOM_W * 16), py % (ROOM_H * 16));
        match kind.as_str() {
            "spawn" => {
                let sname = o.name.to_ascii_uppercase();
                if !crate::generate::is_const_name(&sname) {
                    errs.push(format!("{octx}: spawn needs a name made of letters, digits and _"));
                }
                if !spawn_names.insert(sname.clone()) {
                    errs.push(format!("{octx}: spawn name used twice"));
                }
                let Some(facing) = facing_of(props.get("facing").map_or("", String::as_str)) else {
                    errs.push(format!("{octx}: facing must be down, up, left or right"));
                    continue;
                };
                spawns.push(SpawnOut { name: sname, room, x: lx, y: ly, facing });
            }
            "warp" => {
                let (Some(ww), Some(wh)) = (whole(o.width), whole(o.height)) else {
                    errs.push(format!("{octx}: warp size must be whole pixels"));
                    continue;
                };
                if ww == 0 || wh == 0 || lx + ww > ROOM_W * 16 || ly + wh > ROOM_H * 16 {
                    errs.push(format!("{octx}: warp must be a rectangle inside one room"));
                    continue;
                }
                let (Some(map), Some(spawn)) = (props.get("map"), props.get("spawn")) else {
                    errs.push(format!("{octx}: warp needs `map` and `spawn` properties"));
                    continue;
                };
                warps.push(WarpOut {
                    room,
                    rect: [lx, ly, ww, wh],
                    map: map.to_ascii_uppercase(),
                    spawn: spawn.to_ascii_uppercase(),
                });
            }
            k if KNOWN_THINGS.contains(&k) => {
                things.push(ThingOut {
                    room,
                    x: lx,
                    y: ly,
                    kind: kind.clone(),
                    name: o.name.clone(),
                    props,
                });
            }
            _ => errs.push(format!(
                "{octx}: unknown object type `{kind}` (known: spawn, warp{}{})",
                if KNOWN_THINGS.is_empty() { "" } else { ", " },
                KNOWN_THINGS.join(", ")
            )),
        }
    }
    Some(MapOut { name: name.to_owned(), rooms_w, rooms_h, rooms, spawns, warps, things })
}

/// Check that every warp points at an existing map and spawn.
pub fn check_warps(maps: &[MapOut], errs: &mut Vec<String>) {
    for m in maps {
        for wp in &m.warps {
            match maps.iter().find(|t| t.name == wp.map) {
                None => errs.push(format!("map `{}`: warp to unknown map `{}`", m.name, wp.map)),
                Some(t) if !t.spawns.iter().any(|s| s.name == wp.spawn) => errs.push(format!(
                    "map `{}`: warp to `{}` spawn `{}`, which doesn't exist",
                    m.name, wp.map, wp.spawn
                )),
                Some(_) => {}
            }
        }
    }
}
