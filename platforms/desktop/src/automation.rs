//! Test/debug hooks driven by environment variables (native builds only):
//!
//! - `ISLET_REPLAY=file.replay`: play recorded input instead of the keyboard,
//!   then print the state hash. Afterwards the keyboard takes over.
//! - `ISLET_RECORD=file.replay`: record every tick's input, saved on exit.
//!   The file includes the `#! hash` line, so it can be dropped straight into
//!   `crates/game-core/tests/replays/` as a new golden test.
//! - `ISLET_SCREENSHOT=file.png`: save the window and exit, after the replay
//!   finishes (or after 10 frames without a replay).
//! - `ISLET_SCREENSHOT_TICK=n`: take the screenshot when the game reaches
//!   tick `n` instead.
//! - `ISLET_FAST=1`: while replaying, run up to 64 ticks per displayed frame.
//! - `ISLET_SEED=n`: fixed seed instead of the clock. Replays and recordings
//!   use seed 0 unless this is set, to match the tests.

use game_core::{Buttons, Game};

/// Hooks state. Everything is `None`/empty in the browser.
#[derive(Default)]
pub struct Automation {
    replay: Vec<(Buttons, u32)>,
    replay_pos: usize,
    /// Ticks already played from the current run.
    replay_used: u32,
    replay_done_reported: bool,
    has_replay: bool,
    /// The replay file's text (for its `#! start` line).
    replay_text: Option<String>,
    record_path: Option<String>,
    recording: Vec<(Buttons, u32)>,
    pub screenshot: Option<String>,
    screenshot_tick: Option<u32>,
    fast: bool,
    seed: Option<u32>,
}

impl Automation {
    /// Read the environment variables. Exits the process on a bad replay file.
    pub fn from_env() -> Automation {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
            let mut a = Automation {
                record_path: var("ISLET_RECORD"),
                screenshot: var("ISLET_SCREENSHOT"),
                seed: var("ISLET_SEED").and_then(|s| s.parse().ok()),
                screenshot_tick: var("ISLET_SCREENSHOT_TICK").and_then(|s| s.parse().ok()),
                fast: var("ISLET_FAST").is_some(),
                ..Default::default()
            };
            if let Some(path) = var("ISLET_REPLAY") {
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    eprintln!("cannot read replay {path}: {e}");
                    std::process::exit(1)
                });
                let runs: Result<Vec<_>, _> = game_core::replay::runs(&text).collect();
                a.replay = runs.unwrap_or_else(|e| {
                    eprintln!("{path}: {e}");
                    std::process::exit(1)
                });
                a.has_replay = true;
                a.replay_text = Some(text);
                println!("playing replay {path}");
            }
            a
        }
        #[cfg(target_arch = "wasm32")]
        {
            Automation::default()
        }
    }

    /// Is this an automated run (a replay or a screenshot)?
    pub fn is_active(&self) -> bool {
        self.has_replay || self.screenshot.is_some()
    }

    /// The game to run: at the replay's `#! start` location if replaying.
    pub fn make_game(&self, clock_seed: u32) -> Game {
        let seed = self.seed(clock_seed);
        match &self.replay_text {
            // `#! title`: start on the title screen with the stored save
            // (used to test continuing a saved game).
            Some(text) if text.lines().any(|l| l.trim() == "#! title") => {
                Game::new_title_with_save(
                    seed,
                    crate::storage::read(crate::storage::Slot::Save).as_deref(),
                )
            }
            Some(text) => game_core::replay::new_game(text, seed).unwrap_or_else(|e| {
                eprintln!("replay: {e}");
                std::process::exit(1)
            }),
            // Recordings start in play (like replays); normal sessions
            // start on the title screen.
            None if self.record_path.is_some() => Game::new(seed),
            None => Game::new_title_with_save(
                seed,
                crate::storage::read(crate::storage::Slot::Save).as_deref(),
            ),
        }
    }

    /// Seed for `Game::new`: `ISLET_SEED`, else 0 when replaying/recording
    /// (so results match the tests), else `fallback` (the clock).
    fn seed(&self, fallback: u32) -> u32 {
        match self.seed {
            Some(s) => s,
            None if self.has_replay || self.record_path.is_some() => 0,
            None => fallback,
        }
    }

    /// Input for the next tick: from the replay while it lasts, else `live`.
    pub fn next_input(&mut self, live: Buttons) -> Buttons {
        let b = self.next_replay_input().unwrap_or(live);
        if self.record_path.is_some() {
            match self.recording.last_mut() {
                Some((last, n)) if *last == b => *n += 1,
                _ => self.recording.push((b, 1)),
            }
        }
        b
    }

    fn next_replay_input(&mut self) -> Option<Buttons> {
        loop {
            let &(b, n) = self.replay.get(self.replay_pos)?;
            if self.replay_used < n {
                self.replay_used += 1;
                if self.replay_used == n {
                    // Run finished: move to the next one now, so
                    // `replay_finished` is true right after the last tick.
                    self.replay_pos += 1;
                    self.replay_used = 0;
                }
                return Some(b);
            }
            // Zero-length run: skip it.
            self.replay_pos += 1;
            self.replay_used = 0;
        }
    }

    /// True once a replay was given and all of it has been played.
    pub fn replay_finished(&self) -> bool {
        self.has_replay && self.replay_pos >= self.replay.len()
    }

    /// Call after each tick; reports the hash once when the replay ends.
    pub fn after_tick(&mut self, game: &Game) {
        if self.replay_finished() && !self.replay_done_reported {
            self.replay_done_reported = true;
            println!(
                "replay finished after {} ticks, state hash 0x{:08x}",
                game.frame_count(),
                game.state_hash()
            );
        }
    }

    /// Should we take the screenshot and quit now?
    pub fn screenshot_due(&self, frames_drawn: u32, ticks: u32) -> bool {
        self.screenshot.is_some()
            && match self.screenshot_tick {
                Some(t) => ticks >= t,
                None if self.has_replay => self.replay_finished(),
                None => frames_drawn >= 10,
            }
    }

    /// Ticks to run this frame instead of following real time, if any.
    pub fn fast_ticks(&self, ticks: u32) -> Option<u32> {
        if !(self.fast && self.has_replay && !self.replay_finished()) {
            return None;
        }
        // Stop exactly at the screenshot tick.
        Some(self.screenshot_tick.map_or(64, |t| t.saturating_sub(ticks).clamp(0, 64)))
    }

    /// Save the recording, if any. Call once on exit.
    pub fn finish(&self, game: &Game) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &self.record_path {
            use std::fmt::Write as _;
            let mut out = String::from("# islet replay v1\n");
            let _ = writeln!(out, "# recorded on desktop, {} ticks, seed 0", game.frame_count());
            let _ = writeln!(out, "#! hash 0x{:08x}", game.state_hash());
            for (b, n) in &self.recording {
                let _ = writeln!(out, "{n} {b}");
            }
            match std::fs::write(path, out) {
                Ok(()) => println!("recorded {} ticks to {path}", game.frame_count()),
                Err(e) => eprintln!("cannot write recording {path}: {e}"),
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = game;
    }
}
