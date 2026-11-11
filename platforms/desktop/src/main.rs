//! Desktop + web frontend.
//!
//! Draws the game's 240×160 logical screen into an off-screen texture (a
//! "render target"), then scales that texture up by a whole number and centres
//! it in the window (letterboxing). Gameplay lives in `game-core`; this file
//! only deals with windows, timing and pixels.

// Release builds on Windows are GUI apps (no console window pops up). Debug
// builds keep the console so `println!` output stays visible.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use game_core::{Game, Rgb15, SCREEN_H, SCREEN_W, TICKS_PER_SECOND, test_pattern};
use macroquad::prelude::*;

const DEFAULT_SCALE: i32 = 4;
/// Never simulate more than this many ticks per displayed frame. Prevents a
/// "spiral of death" after the window was dragged or the tab was hidden.
const MAX_TICKS_PER_FRAME: u32 = 4;

/// Window settings, read by macroquad before `main` starts.
fn window_conf() -> Conf {
    Conf {
        window_title: "islet".to_owned(),
        window_width: SCREEN_W as i32 * DEFAULT_SCALE,
        window_height: SCREEN_H as i32 * DEFAULT_SCALE,
        window_resizable: true,
        high_dpi: false,
        ..Default::default()
    }
}

/// Convert a GBA colour to macroquad's colour type.
fn to_mq(c: Rgb15) -> Color {
    let (r, g, b) = c.to_rgb888();
    Color::from_rgba(r, g, b, 255)
}

/// Optional automation hook: `ISLET_SCREENSHOT=out.png` renders a few frames,
/// saves the window contents and exits. Used for headless/CI smoke tests.
/// Not available in the browser (no environment variables there).
fn screenshot_path() -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::env::var("ISLET_SCREENSHOT").ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

/// A camera that maps logical pixels (0,0 = top-left, y grows downwards) onto
/// the render target.
///
/// Note: `Camera2D::from_display_rect` is y-*up* in macroquad 0.4 (negative
/// y zoom), which shows render-target contents upside down. A positive y zoom
/// gives the y-down layout the game uses.
fn logical_camera(w: f32, h: f32, target: RenderTarget) -> Camera2D {
    Camera2D {
        target: vec2(w / 2.0, h / 2.0),
        zoom: vec2(2.0 / w, 2.0 / h),
        render_target: Some(target),
        ..Default::default()
    }
}

// `#[macroquad::main]` turns this `async fn` into the program entry point and
// runs it inside macroquad's event loop. `next_frame().await` hands control
// back to the window system once per displayed frame (essential in browsers,
// which cannot block).
#[macroquad::main(window_conf)]
async fn main() {
    let (w, h) = (f32::from(SCREEN_W), f32::from(SCREEN_H));

    // Off-screen 240×160 texture. Nearest filtering keeps pixels crisp.
    let target = render_target(u32::from(SCREEN_W), u32::from(SCREEN_H));
    target.texture.set_filter(FilterMode::Nearest);
    let camera = logical_camera(w, h, target.clone());

    // Seed from the clock. Only the frontend may read time; core stays pure.
    let seed = (macroquad::miniquad::date::now() * 1000.0) as u64 as u32;
    let mut game = Game::new(seed);

    let tick_dt = 1.0 / TICKS_PER_SECOND as f32;
    let mut accumulator = 0.0_f32;
    let screenshot = screenshot_path();
    let mut frames_drawn = 0_u32;

    loop {
        // --- simulate at a fixed 60 Hz, independent of monitor refresh rate.
        accumulator += get_frame_time();
        let mut ticks = 0;
        while accumulator >= tick_dt && ticks < MAX_TICKS_PER_FRAME {
            game.tick();
            accumulator -= tick_dt;
            ticks += 1;
        }
        if ticks == MAX_TICKS_PER_FRAME {
            accumulator = 0.0;
        }

        // --- draw the logical 240×160 screen into the render target.
        set_camera(&camera);
        clear_background(to_mq(test_pattern::BACKDROP));
        for r in test_pattern::RECTS {
            draw_rectangle(
                f32::from(r.x),
                f32::from(r.y),
                f32::from(r.w),
                f32::from(r.h),
                to_mq(r.color),
            );
        }

        // --- scale it onto the real window with letterboxing.
        set_default_camera();
        clear_background(BLACK);
        let scale = ((screen_width() / w).min(screen_height() / h)).floor().max(1.0);
        let (dw, dh) = (w * scale, h * scale);
        let (dx, dy) =
            (((screen_width() - dw) / 2.0).floor(), ((screen_height() - dh) / 2.0).floor());
        draw_texture_ex(
            &target.texture,
            dx,
            dy,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(dw, dh)), ..Default::default() },
        );

        #[cfg(not(target_arch = "wasm32"))]
        if is_key_pressed(KeyCode::Escape) {
            break;
        }

        frames_drawn += 1;
        if let Some(path) = &screenshot
            && frames_drawn == 10
        {
            get_screen_data().export_png(path);
            println!("saved {path} after {} ticks", game.frame_count());
            break;
        }

        next_frame().await;
    }
}
