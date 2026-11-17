# islet — a small adventure

Explore a small island, find a sword, a shield and a grappling hook, and
clear the ruin in the top-right corner of the island.

## Starting the game

| Version | How |
|---|---|
| Linux | Unpack the archive and run `./islet`. Needs a 2021-or-newer distribution (glibc 2.34) with ALSA, X11 and OpenGL, which desktop installs have. |
| Windows | Unzip and run `islet.exe`. (Windows may warn about an unknown publisher: "More info" → "Run anyway".) |
| macOS | Unzip and open `islet.app`. The app isn't signed: the first time, right-click it → Open → Open. |
| Browser | Open `index.html` through a web server (browsers don't run WebAssembly from `file://`), e.g. `python3 -m http.server` in the unzipped folder, then visit <http://localhost:8000>. Click the game once so it gets the keyboard. |
| Game Boy Advance | Load `islet.gba` in an emulator (e.g. mGBA) or a flash cartridge. |

## Controls

| Action | Keyboard (default) | Gamepad | GBA |
|---|---|---|---|
| Move | WASD / arrow keys | D-pad / left stick | D-pad |
| Item on A (sword at first); talk, read, open chests | Z / Space | A (bottom button) | A |
| Item on B (shield at first) | X | B or X | B |
| Menu: choose items for A/B | Enter | Start / Menu | START |
| Save (in the menu) | Shift | Back / View | SELECT |
| Credits (on the title screen) | X | B | B |

Computer versions only:

| Key | |
|---|---|
| F2 | Options: window size, fullscreen, volume, key bindings |
| F11 | Fullscreen on/off |
| `-` `=` | Music quieter / louder |
| `[` `]` | Sound effects quieter / louder |
| Esc | Quit (desktop) |

In the options screen, move with the d-pad, change values with left/right,
and choose a button's row and press a key to rebind it. "Reset keys" brings
back the defaults.

## Saving

The game saves automatically at every entrance you go through, and from the
menu (START, then SELECT). On the title screen, START continues from the last
save; SELECT starts a new game.

| Version | Save and settings location |
|---|---|
| Linux | `~/.local/share/islet/` |
| Windows | `%APPDATA%\islet\` |
| macOS | `~/Library/Application Support/islet/` |
| Browser | the browser's local storage for the page's address |
| GBA | the cartridge's battery save (SRAM; `islet.sav` next to the ROM in mGBA) |

## Credits

Art, music and sounds: Ninja Adventure by Pixel-boy and AAA (CC0). See
`CREDITS.md` for everything.
