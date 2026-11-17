//! Title screen, dialogue, pause menu and game over (M6), plus building the
//! UI layer (HUD and overlays) every tick. A child module of the crate root,
//! so it can use `Game`'s private fields.

use crate::entity::Kind;
use crate::items::Item;
use crate::rng::Rng;
use crate::ui::UiLayer;
use crate::{Buttons, Game, Mode};
use game_data::{maps, text, things, ui as tiles};

/// Persistence flag set once the ending credits have rolled. Reserved: the
/// map flags (numbered by assetc) stay below it.
pub const CREDITS_FLAG: u16 = 255;
const _: () = assert!(game_data::maps::FLAG_COUNT < CREDITS_FLAG);

/// The credits, one line per UI row ("" = blank).
const CREDITS: [&str; 22] = [
    "I S L E T",
    "a small adventure",
    "",
    "",
    "ART, MUSIC & SOUND",
    "Ninja Adventure",
    "Asset Pack",
    "by Pixel-boy and AAA",
    "(CC0)",
    "",
    "MADE WITH",
    "Rust",
    "macroquad",
    "agb (GBA)",
    "",
    "MAPS",
    "Tiled format",
    "",
    "",
    "THANK YOU",
    "FOR PLAYING!",
    "",
];
/// Ticks per scrolled row.
const CREDITS_ROW_TICKS: u16 = 16;

/// Ticks per typed character in the dialogue box.
const TYPE_TICKS: u8 = 2;
/// Game over: ignore buttons this long (so a held button doesn't skip it).
const GAME_OVER_DELAY: u8 = 30;

/// A dialogue box in progress.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Dialogue {
    /// Text id (`game_data::text::TEXTS`).
    pub text: u16,
    /// Byte offset where the current page starts.
    pub page: u16,
    /// Characters of the page shown so far (typewriter).
    pub shown: u8,
    /// Ticks elapsed (typing speed).
    pub t: u8,
}

impl Dialogue {
    /// Start showing text `text` from its first page.
    pub const fn new(text: u16) -> Dialogue {
        Dialogue { text, page: 0, shown: 0, t: 0 }
    }

    fn rest(&self) -> &'static str {
        let all = text::TEXTS.get(usize::from(self.text)).copied().unwrap_or("");
        all.get(usize::from(self.page)..).unwrap_or("")
    }

    /// The current page's text (lines separated by `\n`).
    pub fn page_text(&self) -> &'static str {
        self.rest().split('\x0c').next().unwrap_or("")
    }

    fn next_page(&self) -> Option<u16> {
        let rest = self.rest();
        rest.find('\x0c').map(|i| self.page + i as u16 + 1)
    }

    fn fully_shown(&self) -> bool {
        usize::from(self.shown) >= self.page_text().len()
    }
}

impl Game {
    pub(crate) fn tick_title(&mut self, t: u16) -> Mode {
        let pressed = self.input.pressed;
        let new_game = pressed.contains(Buttons::START) && self.continue_from.is_none()
            || pressed.contains(Buttons::SELECT) && self.continue_from.is_some();
        if pressed.contains(Buttons::START)
            && let Some(d) = self.continue_from.take()
        {
            // Continue: everything from the save, then fade in at its entrance.
            self.apply_save(&d);
            self.sfx(game_data::audio::sfx::MENU_OK);
            return Mode::FadeOut { t: 0, map: d.map, spawn: d.spawn };
        }
        if pressed.contains(Buttons::B) {
            return Mode::Credits { t: 0, from_title: true };
        }
        if new_game {
            // How long the title was shown is the GBA's only source of
            // randomness; mix it into the seed.
            self.rng = Rng::new(self.rng.state() ^ u32::from(t).wrapping_mul(0x9e37_79b9));
            self.continue_from = None;
            self.sfx(game_data::audio::sfx::MENU_OK);
            return Mode::FadeOut { t: 0, map: maps::START_MAP, spawn: maps::START_SPAWN };
        }
        Mode::Title { t: t.wrapping_add(1) }
    }

    pub(crate) fn tick_credits(&mut self, t: u16, from_title: bool) -> Mode {
        let end = (crate::ui::UI_H as u16 + CREDITS.len() as u16) * CREDITS_ROW_TICKS;
        let skip = t > 30 && self.input.pressed.intersects(Buttons::START | Buttons::A);
        if t >= end || skip {
            return if from_title { Mode::Title { t: 0 } } else { Mode::FadeIn { t: 0 } };
        }
        Mode::Credits { t: t + 1, from_title }
    }

    /// Has the ruin's boss been beaten (its flag set)?
    pub(crate) fn boss_beaten(&self) -> bool {
        maps::MAPS
            .iter()
            .flat_map(|m| m.things.iter())
            .any(|t| t.kind == things::ENEMY && t.a == things::enemy::CYCLOPS && self.flag(t.b))
    }

    pub(crate) fn tick_dialogue(&mut self, mut d: Dialogue) -> Mode {
        d.t = d.t.wrapping_add(1);
        if !d.fully_shown() && d.t.is_multiple_of(TYPE_TICKS) {
            d.shown += 1;
            // A soft blip every third letter.
            if d.shown % 3 == 1 {
                self.sfx(game_data::audio::sfx::TEXT);
            }
        }
        if self.input.pressed.intersects(Buttons::A | Buttons::B) {
            if !d.fully_shown() {
                d.shown = d.page_text().len() as u8; // show the whole page now
            } else if let Some(page) = d.next_page() {
                (d.page, d.shown) = (page, 0);
            } else {
                self.show_item = 0;
                return Mode::Play;
            }
        }
        Mode::Dialogue(d)
    }

    pub(crate) fn tick_pause(&mut self, mut cursor: u8) -> Mode {
        let list = self.inventory.list();
        let count = list.iter().filter(|i| **i != Item::None).count() as u8;
        let pressed = self.input.pressed;
        use game_data::audio::sfx;
        if pressed.contains(Buttons::START) {
            self.sfx(sfx::MENU_OPEN);
            return Mode::Play;
        }
        if pressed.contains(Buttons::SELECT) {
            self.save_request = true;
            self.saved_in_pause = true;
            self.sfx(sfx::MENU_OK);
        }
        if pressed.contains(Buttons::DOWN) && cursor + 1 < count {
            cursor += 1;
            self.sfx(sfx::MENU_MOVE);
        }
        if pressed.contains(Buttons::UP) && cursor > 0 {
            cursor -= 1;
            self.sfx(sfx::MENU_MOVE);
        }
        let item = list.get(usize::from(cursor)).copied().unwrap_or(Item::None);
        if item != Item::None {
            if pressed.contains(Buttons::A) {
                self.inventory.set_a(item);
                self.sfx(sfx::MENU_OK);
            }
            if pressed.contains(Buttons::B) {
                self.inventory.set_b(item);
                self.sfx(sfx::MENU_OK);
            }
        }
        Mode::Pause { cursor }
    }

    pub(crate) fn tick_game_over(&mut self, t: u8) -> Mode {
        if t >= GAME_OVER_DELAY && self.input.pressed.intersects(Buttons::START | Buttons::A) {
            self.hud.health = self.hud.max_health;
            let (map, spawn) = self.respawn;
            return Mode::FadeOut { t: 0, map, spawn };
        }
        Mode::GameOver { t: t.saturating_add(1) }
    }

    /// The text of whatever the player is facing (an NPC or a sign) within
    /// reach. NPCs turn to face the player.
    pub(crate) fn talk_target(&mut self) -> Option<u16> {
        let (cx, cy) = self.player.centre();
        let (vx, vy) = self.player.facing.vector();
        let (px, py) = (cx + vx * 16, cy + vy * 16);
        let facing = self.player.facing;
        for e in &mut self.entities.slots {
            if e.kind != Kind::Npc {
                continue;
            }
            let (x, y, w, h) = e.hitbox();
            if (x..x + w).contains(&px) && (y..y + h).contains(&py) {
                e.dir = facing.opposite();
                return Some(e.timer);
            }
        }
        let room = self.room_index();
        let map = self.map_data()?;
        map.things
            .iter()
            .find(|t| {
                t.kind == things::SIGN
                    && t.room == room
                    && px >> 4 == i32::from(t.x) >> 4
                    && py >> 4 == i32::from(t.y) >> 4
            })
            .map(|t| t.a)
    }

    /// Rebuild the UI layer for this tick.
    pub(crate) fn build_ui(&mut self) {
        let mut ui = UiLayer::default();
        match self.mode {
            Mode::Title { t } => {
                ui.boxed(5, 4, 20, 7);
                ui.text_centred(6, "I S L E T");
                ui.text_centred(8, "a small adventure");
                if self.continue_from.is_some() {
                    ui.boxed(4, 11, 22, 4);
                    ui.text_centred(12, "START: CONTINUE");
                    ui.text_centred(13, "SELECT: NEW GAME");
                } else if self.save_corrupt {
                    ui.boxed(2, 11, 26, 4);
                    ui.text_centred(12, "SAVE DATA DAMAGED!");
                    ui.text_centred(13, "START: NEW GAME");
                } else if t & 32 == 0 {
                    ui.boxed(8, 12, 14, 3);
                    ui.text_centred(13, "PRESS START");
                }
                ui.boxed(8, 17, 14, 3);
                ui.text_centred(18, "B: CREDITS");
            }
            Mode::Credits { t, .. } => {
                ui.fill(0, 0, crate::ui::UI_W, crate::ui::UI_H, tiles::BOX_FILL);
                let first = crate::ui::UI_H - (t / CREDITS_ROW_TICKS) as i32;
                for (i, line) in (0i32..).zip(CREDITS) {
                    let y = first + i;
                    if (0..crate::ui::UI_H).contains(&y) && !line.is_empty() {
                        ui.text_centred(y, line);
                    }
                }
            }
            mode => {
                self.draw_hud(&mut ui);
                match mode {
                    Mode::Dialogue(d) => draw_dialogue(&mut ui, &d),
                    Mode::Pause { cursor } => self.draw_pause(&mut ui, cursor),
                    Mode::GameOver { t } => {
                        ui.boxed(7, 6, 16, 6);
                        ui.text_centred(8, "GAME OVER");
                        if t >= GAME_OVER_DELAY {
                            ui.text_centred(10, "PRESS START");
                        }
                    }
                    _ => {}
                }
            }
        }
        self.ui = ui;
    }

    /// HUD strip: B and A items, gems, hearts.
    fn draw_hud(&self, ui: &mut UiLayer) {
        ui.fill(0, 0, crate::ui::UI_W, 2, tiles::BOX_FILL);
        for (x, label, item) in [(0, b'B', self.inventory.b), (4, b'A', self.inventory.a)] {
            ui.char(x, 0, label);
            if let Some(icon) = item.icon() {
                ui.icon(x + 1, 0, icon);
            }
        }
        ui.icon(8, 0, tiles::GEM);
        ui.number(10, 1, self.hud.gems.min(999), 3);
        if self.map == maps::DUNGEON || self.keys > 0 {
            ui.icon(13, 0, tiles::KEY_ICON);
            ui.number(15, 1, u16::from(self.keys.min(9)), 1);
        }
        let (health, max) = (self.hud.health, self.hud.max_health);
        let mut x = 16;
        let mut half = 0;
        while half < max && x < crate::ui::UI_W - 1 {
            let icon = if health >= half + 2 {
                tiles::HEART_FULL
            } else if health > half {
                tiles::HEART_HALF
            } else {
                tiles::HEART_EMPTY
            };
            ui.icon(x, 0, icon);
            (x, half) = (x + 2, half + 2);
        }
    }

    fn draw_pause(&self, ui: &mut UiLayer, cursor: u8) {
        ui.boxed(4, 2, 22, 16);
        ui.text_centred(3, "INVENTORY");
        for (i, item) in (0i32..).zip(self.inventory.list()) {
            if item == Item::None {
                continue;
            }
            let y = 5 + i * 3;
            if let Some(icon) = item.icon() {
                ui.icon(8, y, icon);
            }
            ui.text(11, y, item.name());
            if self.inventory.a == item {
                ui.text(19, y, "[A]");
            }
            if self.inventory.b == item {
                ui.text(19, y, "[B]");
            }
            if i == i32::from(cursor) {
                ui.put(6, y, tiles::CURSOR);
            }
        }
        ui.text_centred(15, "A/B: SET  START: BACK");
        ui.text_centred(16, if self.saved_in_pause { "GAME SAVED" } else { "SELECT: SAVE" });
    }
}

fn draw_dialogue(ui: &mut UiLayer, d: &Dialogue) {
    ui.boxed(1, 14, 28, 5);
    let (mut x, mut y) = (2, 15);
    for &c in d.page_text().as_bytes().iter().take(usize::from(d.shown)) {
        if c == b'\n' {
            (x, y) = (2, y + 1);
        } else {
            ui.char(x, y, c);
            x += 1;
        }
    }
    if d.fully_shown() && d.t & 16 == 0 {
        ui.char(27, 18, if d.next_page().is_some() { b'v' } else { b'.' });
    }
}
