//! Draws a `FrameView` with the GBA's hardware: rooms go into a tiled
//! background, sprites become hardware objects, fades use the blend unit.
//! No gameplay decisions here, only translation.

use crate::gfx;
use agb::display::object::Object;
use agb::display::tiled::{
    RegularBackground, RegularBackgroundSize, TileEffect, TileFormat, TileSetting,
};
use agb::display::{GraphicsFrame, Priority, WinIn};
use agb::fixnum::{Num, Rect, vec2};
use game_core::{FrameView, HUD_H, ROOM_H, ROOM_W, SCREEN_H, SCREEN_W};

/// The playfield background is 64×64 tiles = 32×32 metatiles and wraps
/// around, so two neighbouring rooms (15 or 9 metatiles apart) always fit.
const MAP_METATILES: i32 = 32;
const UNSET: u8 = 0xff;
/// Off-screen cells written per frame (each is 4 hardware tiles).
const CELL_BUDGET: u32 = 16;

/// Keeps the hardware background in sync with the rooms the core shows.
pub struct Renderer {
    playfield: RegularBackground,
    /// HUD, dialogue and menus (the core's 30×20 UI grid), above everything.
    ui: RegularBackground,
    ui_cache: [u8; game_core::ui::UI_CELLS],
    /// Which metatile each 2×2-tile cell of the background holds, so only
    /// changed cells are rewritten (writing all 540 tiles every frame would
    /// waste most of the frame).
    cache: [u8; (MAP_METATILES * MAP_METATILES) as usize],
}

impl Renderer {
    pub fn new() -> Renderer {
        Renderer {
            playfield: RegularBackground::new(
                Priority::P2,
                RegularBackgroundSize::Background64x64,
                TileFormat::FourBpp,
            ),
            cache: [UNSET; (MAP_METATILES * MAP_METATILES) as usize],
            ui: RegularBackground::new(
                Priority::P0,
                RegularBackgroundSize::Background32x32,
                TileFormat::FourBpp,
            ),
            ui_cache: [UNSET; game_core::ui::UI_CELLS],
        }
    }

    /// Copy changed UI cells to the UI background.
    fn draw_ui(&mut self, cells: &[u8; game_core::ui::UI_CELLS]) {
        let w = game_core::ui::UI_W;
        for y in 0..game_core::ui::UI_H {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let id = cells[i];
                if self.ui_cache[i] == id {
                    continue;
                }
                self.ui_cache[i] = id;
                let setting = if id == 0 {
                    TileSetting::BLANK
                } else {
                    let tile = gfx::UI_TILE_BASE + u16::from(id);
                    let pal = gfx::BG_TILE_PALETTE.get(usize::from(tile)).copied().unwrap_or(0);
                    TileSetting::new(tile, TileEffect::new(false, false, pal))
                };
                self.ui.set_tile((x, y), &gfx::BG_TILES, setting);
            }
        }
    }

    fn is_cached(&self, mx: i32, my: i32, id: u8) -> bool {
        let (mx, my) = (mx & (MAP_METATILES - 1), my & (MAP_METATILES - 1));
        self.cache[(my * MAP_METATILES + mx) as usize] == id
    }

    /// Put metatile `id` at metatile cell (mx, my) of the wrapping map.
    fn put(&mut self, mx: i32, my: i32, id: u8) {
        let (mx, my) = (mx & (MAP_METATILES - 1), my & (MAP_METATILES - 1));
        let slot = &mut self.cache[(my * MAP_METATILES + mx) as usize];
        if *slot == id {
            return;
        }
        *slot = id;
        for (k, (dx, dy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            let tile = u16::from(id) * 4 + k as u16;
            let pal = gfx::BG_TILE_PALETTE.get(usize::from(tile)).copied().unwrap_or(0);
            self.playfield.set_tile(
                (mx * 2 + dx, my * 2 + dy),
                &gfx::BG_TILES,
                TileSetting::new(tile, TileEffect::new(false, false, pal)),
            );
        }
    }

    /// Draw one frame. Returns the playfield scroll offset (for debugging).
    pub fn draw(&mut self, view: &FrameView<'_>, frame: &mut GraphicsFrame<'_>) -> (i32, i32) {
        let (w, h) = (i32::from(ROOM_W), i32::from(ROOM_H));
        let mut scroll = None;
        // Pass 0 writes cells that are on screen (must be right this frame);
        // pass 1 writes off-screen cells, at most CELL_BUDGET per frame, so a
        // scroll's incoming room is spread over a few frames instead of one.
        let mut budget = CELL_BUDGET;
        for pass in 0..2 {
            for layer in view.bg_layers.iter().flatten() {
                let (mx, my) = (i32::from(layer.map_x), i32::from(layer.map_y));
                // Nested loops instead of `i / 15`: the GBA has no divide instruction.
                for ty in 0..h {
                    let sy = i32::from(layer.y) + ty * 16;
                    for tx in 0..w {
                        let sx = i32::from(layer.x) + tx * 16;
                        let visible = sx > -16
                            && sx < i32::from(SCREEN_W)
                            && sy > i32::from(HUD_H) - 16
                            && sy < i32::from(SCREEN_H);
                        if visible != (pass == 0) {
                            continue;
                        }
                        let id = layer.tiles[(ty * w + tx) as usize].0;
                        if pass == 1 {
                            if budget == 0 || self.is_cached(mx + tx, my + ty, id) {
                                continue;
                            }
                            budget -= 1;
                        }
                        self.put(mx + tx, my + ty, id);
                    }
                }
                // Map pixel of this room's corner minus where it appears on
                // screen = the scroll offset (the same for every layer).
                scroll.get_or_insert((
                    ((mx & (MAP_METATILES - 1)) * 16) - i32::from(layer.x),
                    ((my & (MAP_METATILES - 1)) * 16) - i32::from(layer.y),
                ));
            }
        }
        let scroll = scroll.unwrap_or((0, 0));
        self.playfield.set_scroll_pos(scroll);
        let bg = self.playfield.show(frame);

        // The core lists sprites back to front; the GBA draws lower OAM slots
        // on top, so show them front to back.
        for s in view.sprites.iter().rev() {
            let Some(sprite) =
                gfx::SPRITES.get(usize::from(s.id.0)).and_then(|f| f.get(usize::from(s.frame)))
            else {
                continue;
            };
            let mut obj = Object::new(sprite);
            obj.set_pos((i32::from(s.x), i32::from(s.y)))
                .set_hflip(s.flip_x)
                .set_priority(Priority::P1);
            obj.show(frame);
        }

        self.draw_ui(view.ui);
        let ui = self.ui.show(frame);

        // The playfield and sprites only show below the HUD strip; the UI
        // shows everywhere.
        let windows = frame.windows();
        windows
            .win_in(WinIn::Win0)
            .set_pos(Rect::new(
                vec2(0, i32::from(HUD_H)),
                vec2(i32::from(SCREEN_W), i32::from(SCREEN_H - HUD_H)),
            ))
            .enable_background(bg)
            .enable_background(ui)
            .enable_objects()
            .enable_blending();
        windows.win_out().enable_background(ui).enable_blending();

        // Fades: darken everything by fade/16.
        if view.fade > 0 {
            frame
                .blend()
                .darken(Num::from_raw(view.fade.min(16)))
                .enable_background(bg)
                .enable_object()
                .enable_backdrop();
        }
        scroll
    }
}
