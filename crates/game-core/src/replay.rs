//! Replay files: recorded input, used for golden-hash tests and to reproduce
//! bugs. Because `Game` is deterministic, the same inputs always produce the
//! same state on every platform.
//!
//! Format (plain text, one run per line):
//!
//! ```text
//! # comment lines start with '#'
//! 60 RIGHT        <- hold RIGHT for 60 ticks
//! 30 UP+RIGHT
//! 10 -            <- nothing held for 10 ticks
//! ```
//!
//! Optional headers: `#! start <MAP> <SPAWN>` starts the game at that map's
//! spawn instead of the normal start (names as in `assets/manifest.toml` and
//! the map's spawn objects); `#! peaceful` turns enemies off.

use crate::Game;
use crate::input::Buttons;
use core::fmt;

/// What went wrong while reading a replay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ReplayError {
    /// 1-based line number.
    pub line: u32,
    /// Problem description.
    pub kind: ReplayErrorKind,
}

/// Kinds of replay errors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ReplayErrorKind {
    /// The tick count isn't a number.
    BadCount,
    /// Unknown button name.
    BadButtons,
    /// Line doesn't have the form `<count> <buttons>`.
    BadLine,
    /// `#! start` names an unknown map or spawn.
    BadStart,
}

impl fmt::Display for ReplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ReplayErrorKind::BadCount => "tick count is not a number",
            ReplayErrorKind::BadButtons => "unknown button name",
            ReplayErrorKind::BadLine => "expected `<ticks> <buttons>`",
            ReplayErrorKind::BadStart => "`#! start` needs a known map and spawn name",
        };
        write!(f, "replay line {}: {what}", self.line)
    }
}

/// Iterates over `(buttons, ticks)` runs in replay text.
pub struct Runs<'a> {
    lines: core::str::Lines<'a>,
    line_no: u32,
}

/// Parse replay text lazily (no allocation).
pub fn runs(text: &str) -> Runs<'_> {
    Runs { lines: text.lines(), line_no: 0 }
}

impl Iterator for Runs<'_> {
    type Item = Result<(Buttons, u32), ReplayError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let raw = self.lines.next()?;
            self.line_no += 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let err = |kind| Some(Err(ReplayError { line: self.line_no, kind }));
            let mut parts = line.split_whitespace();
            let (Some(count), Some(buttons), None) = (parts.next(), parts.next(), parts.next())
            else {
                return err(ReplayErrorKind::BadLine);
            };
            let Ok(count) = count.parse::<u32>() else {
                return err(ReplayErrorKind::BadCount);
            };
            let Some(buttons) = Buttons::parse(buttons) else {
                return err(ReplayErrorKind::BadButtons);
            };
            return Some(Ok((buttons, count)));
        }
    }
}

/// A new game for this replay: at the `#! start` map/spawn if given,
/// otherwise the normal start.
pub fn new_game(text: &str, seed: u32) -> Result<Game, ReplayError> {
    let mut game = start_game(text, seed)?;
    if text.lines().any(|l| l.trim() == "#! peaceful") {
        game.set_peaceful(true);
    }
    Ok(game)
}

fn start_game(text: &str, seed: u32) -> Result<Game, ReplayError> {
    use game_data::maps;
    for (i, line) in (1u32..).zip(text.lines()) {
        let Some(rest) = line.trim().strip_prefix("#! start") else { continue };
        let err = ReplayError { line: i, kind: ReplayErrorKind::BadStart };
        let mut words = rest.split_whitespace();
        let (Some(map), Some(spawn)) = (words.next(), words.next()) else { return Err(err) };
        let m = maps::NAMES.iter().position(|n| n.eq_ignore_ascii_case(map)).ok_or(err)?;
        let names = maps::SPAWN_NAMES.get(m).ok_or(err)?;
        let s = names.iter().position(|n| n.eq_ignore_ascii_case(spawn)).ok_or(err)?;
        return Ok(Game::new_at(seed, m as u8, s as u8));
    }
    Ok(Game::new(seed))
}

/// Run a whole replay on `game`. Returns the number of ticks played.
/// Checks the whole file first so a typo doesn't leave the game half-played.
pub fn play(game: &mut Game, text: &str) -> Result<u32, ReplayError> {
    for run in runs(text) {
        run?;
    }
    let mut ticks = 0u32;
    for (buttons, count) in runs(text).flatten() {
        for _ in 0..count {
            game.tick(buttons);
        }
        ticks = ticks.saturating_add(count);
    }
    Ok(ticks)
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;

    #[test]
    fn parses_runs_and_skips_comments() {
        let text = "# hello\n\n60 RIGHT\n 5 UP+A \n10 -\n";
        let r: Vec<_> = runs(text).collect();
        assert_eq!(
            r,
            [Ok((Buttons::RIGHT, 60)), Ok((Buttons::UP | Buttons::A, 5)), Ok((Buttons::NONE, 10)),]
        );
    }

    #[test]
    fn reports_errors_with_line_numbers() {
        let e = |t| runs(t).find_map(Result::err);
        let bad_count = ReplayError { line: 2, kind: ReplayErrorKind::BadCount };
        assert_eq!(e("1 A\nx A"), Some(bad_count));
        let bad_buttons = ReplayError { line: 1, kind: ReplayErrorKind::BadButtons };
        assert_eq!(e("1 JUMP"), Some(bad_buttons));
        let bad_line = ReplayError { line: 1, kind: ReplayErrorKind::BadLine };
        assert_eq!(e("1 A B"), Some(bad_line));
    }

    #[test]
    fn start_directive() {
        let g = new_game("#! start testroom start\n1 -", 0).unwrap();
        assert_eq!(g.location().0, game_data::maps::TESTROOM);
        assert!(new_game("#! start nowhere start", 0).is_err());
        assert_eq!(new_game("1 -", 0).unwrap().location().0, game_data::maps::START_MAP);
    }

    #[test]
    fn play_rejects_bad_file_without_ticking() {
        let mut g = Game::new(1);
        assert!(play(&mut g, "10 RIGHT\noops").is_err());
        assert_eq!(g.frame_count(), 0);
        assert_eq!(play(&mut g, "10 RIGHT\n5 -"), Ok(15));
        assert_eq!(g.frame_count(), 15);
    }
}
