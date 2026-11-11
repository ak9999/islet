//! Draws a `FrameView` at logical resolution (240×160).
//!
//! M1 uses placeholder coloured rectangles; M2 replaces them with art from
//! the texture atlas. Only drawing lives here, no gameplay decisions.

use game_core::player::HITBOX;
use game_core::world::TileId;
use game_core::{FrameView, HUD_H, METATILE, ROOM_W, Rgb15, SCREEN_W, SpriteCmd, SpriteId};
use macroquad::prelude::*;

const FLOOR_A: Rgb15 = Rgb15::new(10, 19, 8);
const FLOOR_B: Rgb15 = Rgb15::new(11, 21, 9);
const WALL: Rgb15 = Rgb15::new(15, 12, 9);
const WALL_EDGE: Rgb15 = Rgb15::new(8, 6, 5);
const ROCK: Rgb15 = Rgb15::new(19, 18, 16);
const ROCK_EDGE: Rgb15 = Rgb15::new(9, 9, 8);
const HUD_BG: Rgb15 = Rgb15::new(3, 3, 5);
const HEART: Rgb15 = Rgb15::new(29, 4, 6);
const HEART_EMPTY: Rgb15 = Rgb15::new(10, 3, 4);
const PLAYER_BODY: Rgb15 = Rgb15::new(6, 13, 27);
const PLAYER_HEAD: Rgb15 = Rgb15::new(28, 22, 16);
const PLAYER_EYE: Rgb15 = Rgb15::new(2, 2, 4);
const UNKNOWN: Rgb15 = Rgb15::new(31, 0, 31);

/// Convert a GBA colour to macroquad's colour type.
pub fn to_mq(c: Rgb15) -> Color {
    let (r, g, b) = c.to_rgb888();
    Color::from_rgba(r, g, b, 255)
}

fn rect(x: i32, y: i32, w: i32, h: i32, c: Rgb15) {
    draw_rectangle(x as f32, y as f32, w as f32, h as f32, to_mq(c));
}

/// Draw everything. The caller has already set a 240×160 camera.
pub fn draw(view: &FrameView<'_>, debug: bool) {
    clear_background(to_mq(game_core::color::BACKDROP));

    for layer in view.bg_layers.iter().flatten() {
        let m = i32::from(METATILE);
        for (i, &tile) in layer.tiles.iter().enumerate() {
            let (tx, ty) = ((i % ROOM_W as usize) as i32, (i / ROOM_W as usize) as i32);
            let x = i32::from(layer.x) + tx * m;
            let y = i32::from(layer.y) + ty * m;
            draw_tile(tile, x, y, (tx + ty) % 2 == 0);
        }
    }

    for s in view.sprites {
        draw_sprite(s);
        if debug && s.id == SpriteId::PLAYER {
            let (x, y) = (f32::from(s.x) + HITBOX.x as f32, f32::from(s.y) + HITBOX.y as f32);
            draw_rectangle_lines(x, y, HITBOX.w as f32, HITBOX.h as f32, 1.0, YELLOW);
        }
    }

    draw_hud(view);
}

fn draw_tile(tile: TileId, x: i32, y: i32, checker: bool) {
    let m = i32::from(METATILE);
    match tile {
        TileId::FLOOR => rect(x, y, m, m, if checker { FLOOR_A } else { FLOOR_B }),
        TileId::WALL => {
            rect(x, y, m, m, WALL_EDGE);
            rect(x + 1, y + 1, m - 2, m - 2, WALL);
        }
        TileId::ROCK => {
            rect(x, y, m, m, FLOOR_A);
            rect(x + 1, y + 2, m - 2, m - 3, ROCK_EDGE);
            rect(x + 2, y + 2, m - 4, m - 5, ROCK);
        }
        _ => rect(x, y, m, m, UNKNOWN),
    }
}

/// Placeholder player: blue body, skin-coloured head, eyes showing the facing.
fn draw_sprite(s: &SpriteCmd) {
    let (x, y) = (i32::from(s.x), i32::from(s.y));
    if s.id != SpriteId::PLAYER {
        rect(x, y, 16, 16, UNKNOWN);
        return;
    }
    let facing = s.frame / 4;
    let step = s.frame % 4;
    let bob = i32::from(step % 2); // body dips on frames 1 and 3
    rect(x + 3, y + 7 + bob, 10, 9 - bob, PLAYER_BODY);
    rect(x + 3, y + bob, 10, 8, PLAYER_HEAD);
    // Eyes: none from behind (up), both from the front, one in profile.
    match facing {
        0 => {
            rect(x + 5, y + 3 + bob, 2, 2, PLAYER_EYE);
            rect(x + 9, y + 3 + bob, 2, 2, PLAYER_EYE);
        }
        2 => rect(x + 4, y + 3 + bob, 2, 2, PLAYER_EYE),
        3 => rect(x + 10, y + 3 + bob, 2, 2, PLAYER_EYE),
        _ => rect(x + 3, y + bob, 10, 3, PLAYER_BODY), // up: hair/hood
    }
}

fn draw_hud(view: &FrameView<'_>) {
    rect(0, 0, i32::from(SCREEN_W), i32::from(HUD_H), HUD_BG);
    // Hearts: health is in half-hearts.
    let hearts = view.hud.max_health.div_ceil(2);
    for i in 0..hearts {
        let x = 4 + i32::from(i) * 9;
        let full = view.hud.health >= (i + 1) * 2;
        let half = !full && view.hud.health > i * 2;
        rect(x, 4, 7, 7, HEART_EMPTY);
        if full {
            rect(x, 4, 7, 7, HEART);
        } else if half {
            rect(x, 4, 4, 7, HEART);
        }
    }
}
