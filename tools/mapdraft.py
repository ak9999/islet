#!/usr/bin/env python3
"""Turn an ASCII map draft into a Tiled map (.tmj).

Usage (from the repository root):
    python3 tools/mapdraft.py assets/maps/drafts/overworld.txt

Drafts are a quick way to rough out maps as text. The generated .tmj is what
the game builds from (via `cargo xtask assets`) and what you open in Tiled.
Once a map has been edited in Tiled, treat the .tmj as the source of truth
and stop regenerating it from its draft.

Draft format (blank lines and lines starting with ';' are ignored):

    map NAME ROOMS_W ROOMS_H        output assets/maps/NAME.tmj, size in rooms
    tilesets overworld [interior]   tilesets to reference (generated .tsj)
    legend                          then lines: <char> <TILE_NAME>
    grid                            then ROOMS_H*9 lines of ROOMS_W*15 chars
    stamp NAME W H T1 T2 ...        a W×H block of tile names (row by row)
    place NAME X Y                  put a stamp with its top-left at tile X,Y
    spawn NAME X Y [FACING]         spawn object on tile X,Y (down/up/left/right)
    warp X Y W H MAP SPAWN          warp rectangle in tiles -> map + spawn
    thing TYPE X Y [NAME] [k=v ...] other object (enemy, npc, sign, ...);
                                    quote values with spaces: text="Hi there"

Only uses the Python standard library.
"""

import json
import shlex
import sys
from pathlib import Path

ROOM_W, ROOM_H, TILE = 15, 9, 16
TSJ_DIR = Path("assets/maps/tilesets")


def load_tileset(name):
    tsj = json.loads((TSJ_DIR / f"{name}.tsj").read_text())
    names = {}
    for t in tsj.get("tiles", []):
        for p in t.get("properties", []):
            if p["name"] == "name":
                names[p["value"]] = t["id"]
    return tsj["tilecount"], names


def die(msg):
    sys.exit(f"mapdraft: {msg}")


def main(path):
    lines = Path(path).read_text().splitlines()
    name = None
    rooms_w = rooms_h = 0
    tilesets = []
    legend = {}
    grid = []
    stamps = {}
    objects = []
    mode = None
    for raw in lines:
        line = raw.rstrip("\n")
        if mode == "grid" and line and not line.startswith(";") and not line.split()[0] in (
            "stamp", "place", "spawn", "warp", "thing", "legend", "tilesets", "map"):
            grid.append(line)
            continue
        if not line.strip() or line.lstrip().startswith(";"):
            continue
        # shlex: `thing npc 3 4 text="Hello there"` keeps quoted values whole.
        words = shlex.split(line)
        cmd = words[0]
        if mode == "legend" and len(cmd) == 1 and len(words) == 2:
            legend[cmd] = words[1]
            continue
        mode = None
        if cmd == "map":
            name, rooms_w, rooms_h = words[1], int(words[2]), int(words[3])
        elif cmd == "tilesets":
            tilesets = words[1:]
        elif cmd == "legend":
            mode = "legend"
        elif cmd == "grid":
            mode = "grid"
        elif cmd == "stamp":
            w, h = int(words[2]), int(words[3])
            cells = words[4:]
            if len(cells) != w * h:
                die(f"stamp {words[1]}: expected {w*h} tiles, got {len(cells)}")
            stamps[words[1]] = (w, h, cells)
        elif cmd in ("place", "spawn", "warp", "thing"):
            objects.append(words)
        else:
            die(f"unknown command `{cmd}` in: {line}")

    if not name:
        die("missing `map` line")
    w, h = rooms_w * ROOM_W, rooms_h * ROOM_H
    if len(grid) != h or any(len(r) != w for r in grid):
        bad = [i for i, r in enumerate(grid) if len(r) != w]
        die(f"grid must be {h} lines of {w} chars (got {len(grid)} lines; bad rows {bad[:5]})")

    # Tile name -> gid.
    gid_of = {}
    firstgid = 1
    refs = []
    for ts in tilesets + ["collision"]:
        count, names = load_tileset(ts)
        refs.append({"firstgid": firstgid, "source": f"tilesets/{ts}.tsj"})
        if ts != "collision":
            for n, local in names.items():
                gid_of[n] = firstgid + local
        firstgid += count

    def gid(tile_name, where):
        if tile_name not in gid_of:
            die(f"{where}: unknown tile `{tile_name}`")
        return gid_of[tile_name]

    data = []
    for y, row in enumerate(grid):
        for x, ch in enumerate(row):
            if ch not in legend:
                die(f"grid ({x},{y}): character `{ch}` is not in the legend")
            data.append(gid(legend[ch], f"grid ({x},{y})"))

    objs = []
    next_id = 1

    def add(kind, nm, x, y, ow, oh, props):
        nonlocal next_id
        objs.append({
            "id": next_id, "name": nm, "type": kind, "x": x, "y": y,
            "width": ow, "height": oh, "rotation": 0, "visible": True,
            "properties": [{"name": k, "type": "string", "value": v} for k, v in props],
        })
        next_id += 1

    for words in objects:
        cmd = words[0]
        if cmd == "place":
            sw, sh, cells = stamps[words[1]]
            px, py = int(words[2]), int(words[3])
            for i, c in enumerate(cells):
                x, y = px + i % sw, py + i // sw
                if c != "_":
                    data[y * w + x] = gid(c, f"place {words[1]}")
        elif cmd == "spawn":
            facing = words[4] if len(words) > 4 else "down"
            add("spawn", words[1], int(words[2]) * TILE, int(words[3]) * TILE, TILE, TILE,
                [("facing", facing)])
        elif cmd == "warp":
            x, y, ww, wh = (int(v) * TILE for v in words[1:5])
            add("warp", "", x, y, ww, wh, [("map", words[5]), ("spawn", words[6])])
        elif cmd == "thing":
            kind, x, y = words[1], int(words[2]) * TILE, int(words[3]) * TILE
            rest = words[4:]
            nm = rest.pop(0) if rest and "=" not in rest[0] else ""
            # `\n` in a draft value means a real line break (as in a Tiled
            # multi-line property); a blank line starts a new dialogue page.
            props = [(k, v.replace("\\n", "\n")) for k, v in (r.split("=", 1) for r in rest)]
            add(kind, nm, x, y, TILE, TILE, props)

    empty = [0] * (w * h)

    def layer(lid, lname, d):
        return {"id": lid, "name": lname, "type": "tilelayer", "x": 0, "y": 0,
                "width": w, "height": h, "opacity": 1, "visible": True, "data": d}

    tmj = {
        "type": "map", "version": "1.10", "tiledversion": "1.12.2",
        "orientation": "orthogonal", "renderorder": "right-down",
        "width": w, "height": h, "tilewidth": TILE, "tileheight": TILE,
        "infinite": False, "compressionlevel": -1,
        "nextlayerid": 5, "nextobjectid": next_id,
        "tilesets": refs,
        "layers": [
            layer(1, "ground", data),
            layer(2, "detail", empty),
            layer(3, "collision", empty),
            {"id": 4, "name": "entities", "type": "objectgroup", "x": 0, "y": 0,
             "opacity": 1, "visible": True, "draworder": "topdown", "objects": objs},
        ],
    }
    out = Path("assets/maps") / f"{name}.tmj"
    # One row of tiles per line keeps diffs readable.
    text = json.dumps(tmj, indent=1)
    out.write_text(text + "\n")
    print(f"wrote {out} ({rooms_w}x{rooms_h} rooms, {len(objs)} objects)")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        die("usage: python3 tools/mapdraft.py <draft.txt>")
    main(sys.argv[1])
