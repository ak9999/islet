#!/usr/bin/env python3
"""Take a screenshot of a GBA ROM running in mGBA, without a screen grab.

mGBA can't be scripted from the command line and desktop screenshots are not
always allowed (e.g. GNOME on Wayland), so this tool instead:

1. starts mGBA with its GDB server (`-g`, port 2345),
2. lets the game run for `--wait` seconds, then pauses it,
3. reads video RAM, palettes, sprite attributes (OAM) and display registers
   over the GDB remote protocol,
4. redraws the GBA screen from that data (tile backgrounds + sprites) and
   writes a PNG.

It understands what the islet GBA frontend uses: mode 0, regular 4bpp
backgrounds and 4bpp 1D-mapped sprites. Scroll registers can't be read back
on the GBA, so the playfield scroll comes from the ROM's log line
`frozen at tick N scroll X Y` (build with `--features replay-input` and
`ISLET_FREEZE_TICK=N`; see `cargo xtask gba-snapshot`). The playfield and
sprites are clipped to below the HUD strip, as the frontend's window does.

Usage:  python3 tools/gba_snapshot.py ROM OUT.png [--wait SECONDS] [--scale N]
Only uses the Python standard library.
"""

import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import zlib

W, H, HUD_H = 240, 160, 16


# ------------------------------------------------------------- GDB protocol
class Gdb:
    def __init__(self, sock):
        self.s = sock
        self.buf = b""

    def _read(self, n=1):
        while len(self.buf) < n:
            chunk = self.s.recv(65536)
            if not chunk:
                raise ConnectionError("mGBA closed the GDB connection")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send(self, data, expect_reply=True):
        body = data.encode()
        pkt = b"$" + body + b"#" + f"{sum(body) & 0xff:02x}".encode()
        self.s.sendall(pkt)
        while self._read() != b"+":  # wait for the ack
            pass
        return self.packet() if expect_reply else None

    def packet(self):
        while self._read() != b"$":
            pass
        data = b""
        while True:
            c = self._read()
            if c == b"#":
                self._read(2)
                break
            data += c
        self.s.sendall(b"+")
        return data.decode()

    def read_mem(self, addr, length):
        out = b""
        while length > 0:
            n = min(length, 0x100)  # mGBA rejects larger reads (E06)
            reply = self.send(f"m{addr:x},{n:x}")
            if reply.startswith("E"):
                raise IOError(f"read {addr:#x}: {reply}")
            out += bytes.fromhex(reply)
            addr += n
            length -= n
        return out


def mgba_command(rom):
    if os.environ.get("MGBA"):
        return [os.environ["MGBA"]]
    for exe in ("mgba-qt", "mgba"):
        if shutil.which(exe):
            return [exe]
    # Flatpak: grant the ROM's folder explicitly (`host` does not include
    # /tmp). Without the ROM, mGBA's GDB server accepts but never answers.
    return ["flatpak", "run", f"--filesystem={os.path.dirname(rom)}", "io.mgba.mGBA"]


# --------------------------------------------------------------- rendering
def colour(pal, i):
    v = pal[i]
    r, g, b = v & 31, (v >> 5) & 31, (v >> 10) & 31
    return ((r << 3) | (r >> 2), (g << 3) | (g >> 2), (b << 3) | (b >> 2))


def tile_pixel(vram, base, tile, x, y):
    b = vram[base + tile * 32 + y * 4 + (x >> 1)]
    return (b >> 4) if x & 1 else (b & 15)


BG_SIZES = {0: (256, 256), 1: (512, 256), 2: (256, 512), 3: (512, 512)}
OBJ_SIZES = {
    (0, 0): (8, 8), (0, 1): (16, 16), (0, 2): (32, 32), (0, 3): (64, 64),
    (1, 0): (16, 8), (1, 1): (32, 8), (1, 2): (32, 16), (1, 3): (64, 32),
    (2, 0): (8, 16), (2, 1): (8, 32), (2, 2): (16, 32), (2, 3): (32, 64),
}


def render(io, vram, pal_ram, oam, playfield_scroll):
    pal = struct.unpack("<512H", pal_ram)
    dispcnt = struct.unpack_from("<H", io, 0)[0]
    img = [[colour(pal, 0)] * W for _ in range(H)]

    bgs = []
    for n in range(4):
        if not dispcnt & (1 << (8 + n)):
            continue
        cnt = struct.unpack_from("<H", io, 8 + 2 * n)[0]
        bgs.append((cnt & 3, n, cnt))

    def draw_bg(n, cnt):
        size = BG_SIZES[cnt >> 14]
        char_base = ((cnt >> 2) & 3) * 0x4000
        screen_base = ((cnt >> 8) & 31) * 0x800
        is_playfield = size == (512, 512)
        sx, sy = playfield_scroll if is_playfield else (0, 0)
        for y in range(H):
            if is_playfield and y < HUD_H:
                continue
            for x in range(W):
                mx, my = (x + sx) % size[0], (y + sy) % size[1]
                tx, ty = mx >> 3, my >> 3
                block = (tx >> 5) + (ty >> 5) * (size[0] >> 8)
                entry = struct.unpack_from(
                    "<H", vram, screen_base + block * 0x800 + ((ty & 31) * 32 + (tx & 31)) * 2)[0]
                px, py = mx & 7, my & 7
                if entry & 0x400:
                    px = 7 - px
                if entry & 0x800:
                    py = 7 - py
                c = tile_pixel(vram, char_base, entry & 0x3FF, px, py)
                if c:
                    img[y][x] = colour(pal, (entry >> 12) * 16 + c)

    def draw_objs(prio):
        for i in range(127, -1, -1):  # lower OAM index wins: draw it last
            a0, a1, a2 = struct.unpack_from("<HHH", oam, i * 8)
            if a0 & 0x300 == 0x200 or (a2 >> 10) & 3 != prio:
                continue
            w, h = OBJ_SIZES.get((a0 >> 14, a1 >> 14), (8, 8))
            y0, x0 = a0 & 0xFF, a1 & 0x1FF
            if y0 >= 160:
                y0 -= 256
            if x0 >= 240:
                x0 -= 512
            tile, palbank, hflip = a2 & 0x3FF, a2 >> 12, a1 & 0x1000
            for y in range(h):
                sy = y0 + y
                if sy < HUD_H or sy >= H:
                    continue
                for x in range(w):
                    sx = x0 + x
                    if sx < 0 or sx >= W:
                        continue
                    fx = w - 1 - x if hflip else x
                    t = tile + (y >> 3) * (w >> 3) + (fx >> 3)
                    c = tile_pixel(vram, 0x10000, t, fx & 7, y & 7)
                    if c:
                        img[sy][sx] = colour(pal, 256 + palbank * 16 + c)

    for prio in (3, 2, 1, 0):
        for p, n, cnt in sorted(bgs, key=lambda b: -b[1]):
            if p == prio:
                draw_bg(n, cnt)
        if dispcnt & 0x1000:
            draw_objs(prio)
    return img


def write_png(path, img, scale):
    rows = []
    for row in img:
        line = b"".join(bytes(c) * scale for c in row)
        rows.extend([b"\0" + line] * scale)
    raw = zlib.compress(b"".join(rows), 9)

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF))

    hdr = struct.pack(">IIBBBBB", W * scale, H * scale, 8, 2, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", hdr) + chunk(b"IDAT", raw) + chunk(b"IEND", b""))


# --------------------------------------------------------------------- main
def main():
    args = sys.argv[1:]
    if len(args) < 2:
        sys.exit(__doc__)
    rom, out = os.path.abspath(args[0]), args[1]
    wait = float(args[args.index("--wait") + 1]) if "--wait" in args else 3.0
    scale = int(args[args.index("--scale") + 1]) if "--scale" in args else 2

    cmd = mgba_command(rom) + ["-g", "-C", "mute=1", "-C", "logToStdout=1", "-C", "logLevel.gba.debug=127", rom]
    # Own process group: the Flatpak wrapper starts mgba-qt as a child, and
    # both must be stopped afterwards or the next run finds port 2345 taken.
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                            start_new_session=True)
    log = []
    threading.Thread(target=lambda: log.extend(proc.stdout), daemon=True).start()
    try:
        sock = None
        for _ in range(100):
            try:
                sock = socket.create_connection(("127.0.0.1", 2345), timeout=10)
                break
            except OSError:
                time.sleep(0.2)
        if sock is None:
            sys.exit("gba_snapshot: could not connect to mGBA's GDB server on port 2345")
        gdb = Gdb(sock)
        gdb.send("?")
        gdb.send("c", expect_reply=False)
        time.sleep(wait)
        sock.sendall(b"\x03")  # pause
        gdb.packet()
        io = gdb.read_mem(0x04000000, 0x60)
        pal = gdb.read_mem(0x05000000, 0x400)
        vram = gdb.read_mem(0x06000000, 0x18000)
        oam = gdb.read_mem(0x07000000, 0x400)
        try:
            gdb.send("D")
        except (ConnectionError, OSError):
            pass
    finally:
        try:
            os.killpg(proc.pid, 15)
            proc.wait(timeout=5)
        except (ProcessLookupError, subprocess.TimeoutExpired):
            try:
                os.killpg(proc.pid, 9)
            except ProcessLookupError:
                pass

    text = "".join(log)
    m = re.findall(r"frozen at tick (\d+) scroll (-?\d+) (-?\d+) hash (0x[0-9a-f]+)", text)
    scroll = (int(m[-1][1]), int(m[-1][2])) if m else (0, 0)
    if m:
        print(f"ROM: frozen at tick {m[-1][0]}, scroll {scroll}, state hash {m[-1][3]}")
    else:
        print("ROM did not report a frozen tick; assuming playfield scroll (0, 0)")
    write_png(out, render(io, vram, pal, oam, scroll), scale)
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
