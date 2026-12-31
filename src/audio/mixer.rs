//! Adds the playing sounds together. It runs in the audio callback, so nothing
//! here may allocate, lock or wait after `Mixer::new`.

use super::packs::{FILE_RATE, Sound, SoundPack};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const VOICES: usize = 16;

/// Every sound of one pack, ready for one output rate. By `Sound::index`.
pub struct Bank(Vec<Vec<f32>>);

impl Bank {
    pub fn load(pack: SoundPack, rate: u32) -> Bank {
        let sounds = Sound::all().map(|sound| {
            let (samples, _) = pack.samples(sound).as_chunks::<2>();
            let samples: Vec<f32> = samples
                .iter()
                .map(|bytes| f32::from(i16::from_le_bytes(*bytes)) / 32768.0 * pack.gain())
                .collect();
            convert(&samples, rate)
        });
        Bank(sounds.collect())
    }
}

/// Converts samples from `FILE_RATE` to `rate`.
fn convert(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == FILE_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let step = f64::from(FILE_RATE) / f64::from(rate);
    let length = (samples.len() as f64 / step) as usize;
    (0..length)
        .map(|index| {
            let place = index as f64 * step;
            let left = place as usize;
            let right = (left + 1).min(samples.len() - 1);
            let part = (place - left as f64) as f32;
            samples[left] + (samples[right] - samples[left]) * part
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Voice {
    sound: usize,
    /// Next sample to play.
    position: usize,
    /// Counts up, so that the smallest is the oldest.
    started: u64,
}

pub struct Mixer {
    bank: Bank,
    channels: usize,
    /// Bits of the slider value, an `f32` from 0 to 1.
    volume: Arc<AtomicU32>,
    voices: [Option<Voice>; VOICES],
    started: u64,
}

impl Mixer {
    pub fn new(bank: Bank, channels: usize, volume: Arc<AtomicU32>) -> Mixer {
        Mixer {
            bank,
            channels: channels.max(1),
            volume,
            voices: [None; VOICES],
            started: 0,
        }
    }

    /// Starts a sound. Without a free voice it replaces the oldest.
    pub fn start(&mut self, sound: Sound) {
        self.started += 1;
        let voice = Voice {
            sound: sound.index(),
            position: 0,
            started: self.started,
        };
        // A free voice sorts before every used one.
        let slot = self
            .voices
            .iter_mut()
            .min_by_key(|slot| slot.map_or(0, |voice| voice.started));
        if let Some(slot) = slot {
            *slot = Some(voice);
        }
    }

    /// Writes the next samples, the same to every channel.
    pub fn fill(&mut self, out: &mut [f32]) {
        let volume = f32::from_bits(self.volume.load(Ordering::Relaxed));
        // Loudness is not linear to the ear.
        let gain = volume * volume;
        out.fill(0.0);
        for slot in &mut self.voices {
            let Some(voice) = slot else { continue };
            let rest = &self.bank.0[voice.sound][voice.position..];
            let frames = out.chunks_exact_mut(self.channels);
            let played = rest.len().min(frames.len());
            for (frame, sample) in frames.zip(rest) {
                for out in frame {
                    *out += sample * gain;
                }
            }
            voice.position += played;
            if played == rest.len() {
                *slot = None;
            }
        }
        for out in out {
            *out = out.clamp(-1.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::packs::Class;
    use super::*;

    const PRESS: Sound = Sound::Press(Class::Row0);
    const OTHER: Sound = Sound::Press(Class::Row1);

    /// `PRESS` plays `press`, and every other sound plays `other`.
    fn mixer(press: &[f32], other: &[f32], channels: usize, volume: f32) -> Mixer {
        let mut sounds = vec![other.to_vec(); Sound::all().count()];
        sounds[PRESS.index()] = press.to_vec();
        let volume = Arc::new(AtomicU32::new(volume.to_bits()));
        Mixer::new(Bank(sounds), channels, volume)
    }

    fn next<const N: usize>(mixer: &mut Mixer) -> [f32; N] {
        let mut out = [9.0; N];
        mixer.fill(&mut out);
        out
    }

    #[test]
    fn silent_without_voices() {
        assert_eq!(next(&mut mixer(&[], &[], 2, 1.0)), [0.0; 4]);
    }

    #[test]
    fn sounds_add_up() {
        let mut mixer = mixer(&[0.25; 2], &[0.25; 3], 1, 1.0);
        mixer.start(PRESS);
        mixer.start(OTHER);
        assert_eq!(next(&mut mixer), [0.5, 0.5, 0.25, 0.0]);
        assert_eq!(next(&mut mixer), [0.0; 2]);
    }

    #[test]
    fn the_output_stays_in_range() {
        for (sample, limit) in [(0.9, 1.0), (-0.9, -1.0)] {
            let mut mixer = mixer(&[sample; 4], &[], 1, 1.0);
            for _ in 0..VOICES {
                mixer.start(PRESS);
            }
            assert_eq!(next(&mut mixer), [limit; 4]);
        }
    }

    #[test]
    fn a_new_sound_replaces_the_oldest() {
        let mut mixer = mixer(&[0.5; 4], &[0.0; 4], 1, 1.0);
        mixer.start(PRESS);
        for _ in 1..VOICES {
            mixer.start(OTHER);
        }
        assert_eq!(next(&mut mixer), [0.5]);
        mixer.start(OTHER);
        assert_eq!(next(&mut mixer), [0.0]);
    }

    #[test]
    fn volume_is_squared_and_zero_is_silent() {
        for (volume, expected) in [(1.0, 0.8), (0.5, 0.2), (0.0, 0.0)] {
            let mut mixer = mixer(&[0.8], &[], 1, volume);
            mixer.start(PRESS);
            assert_eq!(next(&mut mixer), [expected]);
        }
    }

    #[test]
    fn mono_goes_to_every_channel() {
        for channels in [1, 2, 6] {
            let mut mixer = mixer(&[0.1, 0.2, 0.3], &[], channels, 1.0);
            mixer.start(PRESS);
            let mut out = Vec::new();
            // One frame, then the rest: the sound goes on where it stopped.
            for frames in [1, 3] {
                let mut part = vec![9.0; frames * channels];
                mixer.fill(&mut part);
                out.extend(part);
            }
            let expected: Vec<f32> = [0.1, 0.2, 0.3, 0.0]
                .into_iter()
                .flat_map(|sample| std::iter::repeat_n(sample, channels))
                .collect();
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn conversion_keeps_the_length_and_shape() {
        let second: Vec<f32> = (0..FILE_RATE).map(|i| i as f32 / 44_100.0).collect();
        assert_eq!(convert(&second, FILE_RATE), second);
        for rate in [48_000, 96_000, 22_050] {
            let converted = convert(&second, rate);
            assert!(converted.len().abs_diff(rate as usize) <= 1);
            assert!((converted[rate as usize / 2] - 0.5).abs() < 0.001);
        }
        assert!(convert(&[], 48_000).is_empty());
    }

    #[test]
    fn a_pack_loads_at_the_output_rate() {
        let bank = Bank::load(SoundPack::MxBlack, 48_000);
        let press = &bank.0[Sound::Press(Class::Row2).index()];
        // 2914 samples at 44,100 Hz.
        assert!(press.len().abs_diff(3172) <= 1);
        let peak = press.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!((0.6..=1.0).contains(&peak), "{peak}");
    }
}
