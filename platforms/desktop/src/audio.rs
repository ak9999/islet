//! Plays the core's `AudioEvents` with macroquad's audio: one-shot sound
//! effects and one looping music track. Also owns the volume settings.
//!
//! Sounds are decoded in background coroutines, never blocking the game: in a
//! browser decoding is asynchronous (and may not happen at all without an
//! audio device), so the game starts at once and each sound works as soon as
//! it's ready.

use crate::audio_data;
use game_core::AudioEvents;
use macroquad::audio::{
    PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound,
};
use macroquad::experimental::coroutines::start_coroutine;
use std::sync::{Arc, Mutex};

/// Volume steps (0 = off … 4 = full).
pub const MAX_STEP: u8 = 4;

/// Sounds filled in by the loader coroutines.
/// (`Arc<Mutex<…>>` because macroquad's coroutines must be `Send`.)
type Slots = Arc<Mutex<Vec<Option<Sound>>>>;

pub struct Audio {
    sfx: Slots,
    music: Slots,
    /// Music tracks whose decoding has been started.
    requested: Vec<bool>,
    /// Track the core wants, and whether it's actually playing yet.
    wanted: u8,
    started: bool,
    /// Music volume step.
    pub music_step: u8,
    /// Sound effect volume step.
    pub sound_step: u8,
    muted: bool,
}

fn level(step: u8) -> f32 {
    f32::from(step) / f32::from(MAX_STEP)
}

impl Audio {
    /// Start loading the sound effects. `muted` skips all audio.
    pub fn new(muted: bool) -> Audio {
        let sfx: Slots = Arc::new(Mutex::new((0..audio_data::SFX.len()).map(|_| None).collect()));
        let music: Slots =
            Arc::new(Mutex::new((0..audio_data::MUSIC.len()).map(|_| None).collect()));
        if !muted {
            let slots = sfx.clone();
            start_coroutine(async move {
                for (i, bytes) in audio_data::SFX.iter().enumerate() {
                    if let Ok(s) = load_sound_from_bytes(bytes).await
                        && let Ok(mut v) = slots.lock()
                    {
                        v[i] = Some(s);
                    }
                }
            });
        }
        Audio {
            sfx,
            music,
            requested: vec![false; audio_data::MUSIC.len()],
            wanted: 0,
            started: false,
            music_step: 3,
            sound_step: 4,
            muted,
        }
    }

    /// Start this frame's sounds and keep the right music playing.
    pub fn play(&mut self, ev: AudioEvents) {
        if self.muted {
            return;
        }
        for id in ev.sounds() {
            if let Some(Some(s)) =
                self.sfx.lock().ok().and_then(|v| v.get(usize::from(id)).cloned())
            {
                play_sound(&s, PlaySoundParams { looped: false, volume: level(self.sound_step) });
            }
        }
        if ev.music != self.wanted {
            if self.started
                && let Some(Some(old)) = self.music_slot(self.wanted)
            {
                stop_sound(&old);
            }
            (self.wanted, self.started) = (ev.music, false);
        }
        let i = usize::from(self.wanted);
        if i == 0 || self.started {
            return;
        }
        if !self.requested[i] {
            self.requested[i] = true;
            let slots = self.music.clone();
            start_coroutine(async move {
                if let Ok(s) = load_sound_from_bytes(audio_data::MUSIC[i]).await
                    && let Ok(mut v) = slots.lock()
                {
                    v[i] = Some(s);
                }
            });
        }
        if let Some(Some(s)) = self.music_slot(self.wanted) {
            play_sound(&s, PlaySoundParams { looped: true, volume: level(self.music_step) });
            self.started = true;
        }
    }

    fn music_slot(&self, i: u8) -> Option<Option<Sound>> {
        self.music.lock().ok().and_then(|v| v.get(usize::from(i)).cloned())
    }

    /// Apply a changed music volume to the track that's playing.
    pub fn apply_music_volume(&self) {
        if self.started
            && let Some(Some(s)) = self.music_slot(self.wanted)
        {
            set_sound_volume(&s, level(self.music_step));
        }
    }
}
