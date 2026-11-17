//! Plays the core's `AudioEvents` with agb's software mixer: one-shot
//! sound effects plus one looping music channel.

use crate::audio_data;
use agb::fixnum::Num;
use agb::sound::mixer::{ChannelId, Mixer, SoundChannel};
use game_core::AudioEvents;

pub struct Sound<'a> {
    mixer: Mixer<'a>,
    music: Option<ChannelId>,
    playing: u8,
}

impl<'a> Sound<'a> {
    pub fn new(mixer: Mixer<'a>) -> Sound<'a> {
        Sound { mixer, music: None, playing: 0 }
    }

    /// Start this frame's sounds, switch music if needed, and mix.
    pub fn frame(&mut self, ev: AudioEvents) {
        for id in ev.sounds() {
            if let Some(&data) = audio_data::SFX.get(usize::from(id)) {
                // If every channel is busy the sound is simply skipped.
                let _ = self.mixer.play_sound(SoundChannel::new(data));
            }
        }
        if ev.music != self.playing {
            if let Some(ch) = self.music.take().and_then(|id| self.mixer.channel(&id)) {
                ch.stop();
            }
            self.playing = ev.music;
            if let Some(Some(data)) = audio_data::MUSIC.get(usize::from(ev.music)) {
                let mut ch = SoundChannel::new_high_priority(*data);
                // Half volume leaves headroom for effects on top.
                ch.should_loop().volume(Num::from_raw(128));
                self.music = self.mixer.play_sound(ch);
            }
        }
        self.mixer.frame();
    }
}
