#!/usr/bin/env python3
"""Check that a screenshot shows a picture, not a blank window.

Decodes an 8-bit, non-interlaced PNG (greyscale, RGB or RGBA: what
macroquad, Chrome and tools/gba_snapshot.py write), counts its distinct
colours and fails if there are fewer than --min (default 8). Prints the size
and colour count. Used by `cargo xtask smoke`. Only uses the standard library.

Usage:  python3 tools/png_check.py SHOT.png [--min N]
"""

import struct
import sys
import zlib


def decode(path):
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG file")
    pos, idat, ihdr = 8, b"", None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        if kind == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        pos += 12 + length
    w, h, depth, ctype, _, _, interlace = ihdr
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(ctype)
    if depth != 8 or channels is None or interlace:
        raise ValueError(f"unsupported PNG (depth {depth}, type {ctype}, interlace {interlace})")
    raw = zlib.decompress(idat)
    stride = w * channels
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(h):
        f = raw[i]
        line = bytearray(raw[i + 1 : i + 1 + stride])
        i += 1 + stride
        for x in range(stride):
            a = line[x - channels] if x >= channels else 0
            b = prev[x]
            c = prev[x - channels] if x >= channels else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[x] = (line[x] + pred) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, channels, rows


def main():
    args = sys.argv[1:]
    minimum = 8
    if "--min" in args:
        k = args.index("--min")
        minimum = int(args[k + 1])
        del args[k : k + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    w, h, ch, rows = decode(args[0])
    colours = set()
    for row in rows[:: max(1, h // 80)]:
        for x in range(0, len(row), ch):
            colours.add(row[x : x + min(ch, 3)])
    print(f"{w}x{h}, {len(colours)} colours")
    if len(colours) < minimum:
        sys.exit(f"{args[0]}: only {len(colours)} colours, looks blank")


if __name__ == "__main__":
    main()
