//! Audio (M8): sound effects and music.
//!
//! - Desktop plays the curated `.wav`/`.ogg` files as they are (embedded with
//!   `include_bytes!`).
//! - The GBA mixer plays signed 8-bit mono samples at a fixed rate with no
//!   resampling, so assetc decodes, mixes down, resamples and converts here.
//!   Music becomes a long looping sample (there are no tracker `.xm` files in
//!   the pack; see docs/DECISIONS.md).

use crate::generate::{HEADER, ImageSource, is_const_name};
use crate::manifest::Manifest;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Cursor;

/// GBA mixer rate (agb `Frequency::Hz10512`): lowest CPU cost.
pub const GBA_RATE: u32 = 10512;
/// Default cap on GBA music length (seconds), to bound ROM use.
const DEFAULT_GBA_SECONDS: u32 = 60;

pub const GBA_SFX_DIR: &str = "platforms/gba/sfx";
pub const GBA_AUDIO_RS: &str = "platforms/gba/src/generated/audio.rs";
pub const DESKTOP_AUDIO_RS: &str = "platforms/desktop/src/generated/audio.rs";

/// Decoded audio: mono samples in -1.0..=1.0 at `rate` Hz.
pub struct Pcm {
    pub rate: u32,
    pub samples: Vec<f32>,
}

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}
fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]))
}

/// Minimal WAV reader: PCM 8/16-bit, mono or stereo.
pub fn decode_wav(b: &[u8]) -> Result<Pcm, String> {
    if b.get(0..4) != Some(b"RIFF") || b.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let (mut channels, mut rate, mut bits) = (0u16, 0u32, 0u16);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32le(b, i + 4).ok_or("truncated")? as usize;
        let body = i + 8;
        match id {
            b"fmt " => {
                let format = u16le(b, body).ok_or("truncated fmt")?;
                if format != 1 {
                    return Err(format!("only PCM WAV is supported (format {format})"));
                }
                channels = u16le(b, body + 2).ok_or("truncated fmt")?;
                rate = u32le(b, body + 4).ok_or("truncated fmt")?;
                bits = u16le(b, body + 14).ok_or("truncated fmt")?;
            }
            b"data" => {
                if channels == 0 || !matches!(bits, 8 | 16) {
                    return Err(format!("unsupported WAV: {channels} channels, {bits} bits"));
                }
                let data = b.get(body..(body + size).min(b.len())).ok_or("truncated data")?;
                let width = usize::from(bits / 8) * usize::from(channels);
                let samples = data
                    .chunks_exact(width)
                    .map(|frame| {
                        let sum: f32 = (0..usize::from(channels))
                            .map(|c| {
                                if bits == 16 {
                                    f32::from(i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]))
                                        / 32768.0
                                } else {
                                    (f32::from(frame[c]) - 128.0) / 128.0
                                }
                            })
                            .sum();
                        sum / f32::from(channels)
                    })
                    .collect();
                return Ok(Pcm { rate, samples });
            }
            _ => {}
        }
        i = body + size + (size & 1);
    }
    Err("WAV has no data chunk".into())
}

/// Ogg Vorbis → mono.
pub fn decode_ogg(b: &[u8]) -> Result<Pcm, String> {
    let mut r =
        lewton::inside_ogg::OggStreamReader::new(Cursor::new(b)).map_err(|e| e.to_string())?;
    let channels = usize::from(r.ident_hdr.audio_channels.max(1));
    let rate = r.ident_hdr.audio_sample_rate;
    let mut samples = Vec::new();
    while let Some(packet) = r.read_dec_packet_itl().map_err(|e| e.to_string())? {
        for frame in packet.chunks_exact(channels) {
            let sum: f32 = frame.iter().map(|&s| f32::from(s) / 32768.0).sum();
            samples.push(sum / channels as f32);
        }
    }
    Ok(Pcm { rate, samples })
}

/// Downsample by averaging each output sample's window of input samples
/// (a box filter: cheap, and enough to avoid harsh aliasing).
pub fn resample(p: &Pcm, to: u32) -> Vec<f32> {
    if p.samples.is_empty() || p.rate == 0 {
        return Vec::new();
    }
    let ratio = f64::from(p.rate) / f64::from(to);
    let n = (p.samples.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let start = (i as f64 * ratio) as usize;
            let end = (((i + 1) as f64 * ratio) as usize).clamp(start + 1, p.samples.len());
            let window = &p.samples[start.min(p.samples.len() - 1)..end];
            window.iter().sum::<f32>() / window.len() as f32
        })
        .collect()
}

/// Signed 8-bit, padded to a multiple of 8 bytes (with silence).
pub fn to_i8(samples: &[f32]) -> Vec<u8> {
    let mut out: Vec<u8> =
        samples.iter().map(|&s| ((s.clamp(-1.0, 1.0) * 127.0).round() as i8) as u8).collect();
    while !out.len().is_multiple_of(8) {
        out.push(0);
    }
    out
}

fn decode(rel: &str, bytes: &[u8]) -> Result<Pcm, String> {
    if rel.ends_with(".ogg") { decode_ogg(bytes) } else { decode_wav(bytes) }
}

/// Validate audio and produce all audio outputs.
pub fn generate(
    m: &Manifest,
    src: &dyn ImageSource,
    errs: &mut Vec<String>,
) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut names = std::collections::BTreeSet::new();
    let mut check_name = |n: &str, errs: &mut Vec<String>| {
        if !is_const_name(n) || !names.insert(n.to_owned()) {
            errs.push(format!("sound/music `{n}`: name must be UPPER_SNAKE_CASE and unique"));
        }
    };
    if m.sound.len() > 32 {
        errs.push("at most 32 sounds (the core reports them as a 32-bit mask)".into());
    }

    // GBA data + Rust glue.
    let mut gba = String::new();
    let _ = writeln!(
        gba,
        "//! {HEADER}\n//!\n//! Sound effects and music as signed 8-bit mono at {GBA_RATE} Hz.\n"
    );
    let _ = writeln!(gba, "use agb::sound::mixer::SoundData;\n");
    let _ = writeln!(gba, "/// Forces 4-byte alignment (required by the mixer).");
    let _ = writeln!(gba, "#[repr(C, align(4))]\npub struct Aligned<T>(pub T);\n");
    let mut desk = format!(
        "//! {HEADER}\n//!\n//! Sound and music files, embedded (paths relative to this file).\n\n"
    );

    let mut sfx_entries = Vec::new();
    for s in &m.sound {
        check_name(&s.name, errs);
        let bytes = match src.load_bytes(&s.file) {
            Ok(b) => b,
            Err(e) => {
                errs.push(format!("sound `{}`: {e}", s.name));
                continue;
            }
        };
        match decode(&s.file, &bytes) {
            Ok(pcm) => {
                let raw = to_i8(&resample(&pcm, GBA_RATE));
                let file = format!("{}.raw", s.name.to_lowercase());
                let _ = writeln!(
                    gba,
                    "static SFX_{}: Aligned<[u8; {}]> = Aligned(*include_bytes!(\"../../sfx/{file}\"));",
                    s.name,
                    raw.len()
                );
                files.insert(format!("{GBA_SFX_DIR}/{file}"), raw);
                sfx_entries.push((s.name.clone(), s.file.clone()));
            }
            Err(e) => errs.push(format!("sound `{}` ({}): {e}", s.name, s.file)),
        }
    }
    let mut music_entries = Vec::new();
    for mu in &m.music {
        check_name(&mu.name, errs);
        let bytes = match src.load_bytes(&mu.file) {
            Ok(b) => b,
            Err(e) => {
                errs.push(format!("music `{}`: {e}", mu.name));
                continue;
            }
        };
        match decode(&mu.file, &bytes) {
            Ok(pcm) => {
                let mut samples = resample(&pcm, GBA_RATE);
                let max = (mu.gba_seconds.unwrap_or(DEFAULT_GBA_SECONDS) * GBA_RATE) as usize;
                samples.truncate(max);
                let raw = to_i8(&samples);
                let file = format!("music_{}.raw", mu.name.to_lowercase());
                let _ = writeln!(
                    gba,
                    "static MUSIC_{}: Aligned<[u8; {}]> = Aligned(*include_bytes!(\"../../sfx/{file}\"));",
                    mu.name,
                    raw.len()
                );
                files.insert(format!("{GBA_SFX_DIR}/{file}"), raw);
                music_entries.push((mu.name.clone(), mu.file.clone()));
            }
            Err(e) => errs.push(format!("music `{}` ({}): {e}", mu.name, mu.file)),
        }
    }

    let _ = writeln!(gba, "\n/// Sound effects by id (`game_data::audio::sfx::*`).");
    let _ = writeln!(gba, "pub static SFX: [SoundData; {}] = [", sfx_entries.len());
    for (n, _) in &sfx_entries {
        let _ = writeln!(
            gba,
            "    // SAFETY: 4-byte aligned, padded to whole samples.\n    unsafe {{ SoundData::new(&SFX_{n}.0) }},"
        );
    }
    let _ =
        writeln!(gba, "];\n\n/// Music by id (`game_data::audio::music::*`); index 0 = silence.");
    let _ = writeln!(
        gba,
        "pub static MUSIC: [Option<SoundData>; {}] = [\n    None,",
        music_entries.len() + 1
    );
    for (n, _) in &music_entries {
        let _ = writeln!(
            gba,
            "    // SAFETY: as above.\n    Some(unsafe {{ SoundData::new(&MUSIC_{n}.0) }}),"
        );
    }
    let _ = writeln!(gba, "];");
    files.insert(GBA_AUDIO_RS.into(), gba.into_bytes());

    let _ = writeln!(desk, "/// Sound effect files by id.");
    let _ = writeln!(desk, "pub static SFX: [&[u8]; {}] = [", sfx_entries.len());
    for (_, f) in &sfx_entries {
        let _ = writeln!(desk, "    include_bytes!(\"../../../../assets/{f}\"),");
    }
    let _ = writeln!(desk, "];\n\n/// Music files by id; index 0 = silence.");
    let _ = writeln!(desk, "pub static MUSIC: [&[u8]; {}] = [\n    &[],", music_entries.len() + 1);
    for (_, f) in &music_entries {
        let _ = writeln!(desk, "    include_bytes!(\"../../../../assets/{f}\"),");
    }
    let _ = writeln!(desk, "];");
    files.insert(DESKTOP_AUDIO_RS.into(), desk.into_bytes());
    files
}

/// `game_data::audio`: ids, and the music of each map.
pub fn gen_audio_rs(m: &Manifest, map_music: &[u8]) -> String {
    let mut s = format!("//! {HEADER}\n//!\n//! Sound effect and music ids.\n\n");
    let _ = writeln!(s, "/// Sound effect ids (bit numbers in the core's audio event mask).");
    let _ = writeln!(
        s,
        "pub mod sfx {{\n    /// Number of sound effects.\n    pub const COUNT: usize = {};",
        m.sound.len()
    );
    for (i, sd) in m.sound.iter().enumerate() {
        let _ = writeln!(s, "    pub const {}: u8 = {i};", sd.name);
    }
    let _ = writeln!(
        s,
        "}}\n\n/// Music ids; 0 = silence.\npub mod music {{\n    /// No music.\n    pub const NONE: u8 = 0;"
    );
    for (i, mu) in m.music.iter().enumerate() {
        let _ = writeln!(s, "    pub const {}: u8 = {};", mu.name, i + 1);
    }
    let _ = writeln!(s, "}}\n\n/// Music of each map (`maps::*` index).");
    let list = map_music.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");
    let _ = writeln!(s, "pub static MAP_MUSIC: [u8; {}] = [{list}];", map_music.len());
    s
}

/// Music id for each map from the manifest's `music = "NAME"`.
pub fn map_music(m: &Manifest, errs: &mut Vec<String>) -> Vec<u8> {
    m.map
        .iter()
        .map(|d| match &d.music {
            None => 0,
            Some(n) => match m.music.iter().position(|mu| &mu.name == n) {
                Some(i) => (i + 1) as u8,
                None => {
                    errs.push(format!("map `{}`: unknown music `{n}`", d.name));
                    0
                }
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_and_resample() {
        // 4 stereo 16-bit frames at 21024 Hz: L=+0.5, R=-0.5 → mono 0.
        let mut b = Vec::new();
        b.extend(b"RIFF\0\0\0\0WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        b.extend(21024u32.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(4u16.to_le_bytes());
        b.extend(16u16.to_le_bytes());
        b.extend(b"data");
        b.extend(16u32.to_le_bytes());
        for _ in 0..4 {
            b.extend(16384i16.to_le_bytes());
            b.extend(16384i16.to_le_bytes());
        }
        let p = decode_wav(&b).unwrap();
        assert_eq!((p.rate, p.samples.len()), (21024, 4));
        assert!((p.samples[0] - 0.5).abs() < 0.01);
        let r = resample(&p, 10512);
        assert_eq!(r.len(), 2, "half the rate, half the samples");
        let raw = to_i8(&r);
        assert_eq!(raw.len(), 8, "padded");
        assert_eq!(raw[0] as i8, 64);
    }
}
