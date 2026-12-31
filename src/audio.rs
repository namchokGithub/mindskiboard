//! Key sounds. This side knows sounds only, never which key was pressed.

mod mixer;
mod output;
mod packs;
mod power;

pub use output::Sounds;
pub use packs::{Class, Sound, SoundPack};

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant};

/// Sounds that may wait at once. More than that is dropped.
const WAITING: usize = 32;
/// A sound that waited longer than this no longer fits its key press.
const LATE: Duration = Duration::from_millis(100);

/// A sound on its way to the audio thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub sound: Sound,
    asked_at: Instant,
}

/// The sound to play after `first` was received. Opening or starting the output
/// can take long. The sounds asked for meanwhile must not all play at once, so
/// a late one gives way to a newer one. The newest plays even if it is late.
fn catch_up(mut first: Waiting, waiting: &Receiver<Waiting>, now: Instant) -> Sound {
    while now.saturating_duration_since(first.asked_at) > LATE
        && let Ok(newer) = waiting.try_recv()
    {
        first = newer;
    }
    first.sound
}

/// Hands sounds to the audio thread, from any thread.
#[derive(Clone)]
pub struct SoundSender(SyncSender<Waiting>);

impl SoundSender {
    pub fn pair() -> (SoundSender, Receiver<Waiting>) {
        let (sender, receiver) = sync_channel(WAITING);
        (SoundSender(sender), receiver)
    }

    /// Never waits and never fails: typing goes before sound.
    pub fn play(&self, sound: Sound) {
        let _ = self.0.try_send(Waiting {
            sound,
            asked_at: Instant::now(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Sound = Sound::Press(Class::Row1);
    const END: Sound = Sound::Release(Class::Row1);

    fn asked(sound: Sound, asked_at: Instant) -> Waiting {
        Waiting { sound, asked_at }
    }

    #[test]
    fn late_sounds_give_way_to_newer_ones() {
        let (sender, waiting) = sync_channel(WAITING);
        let start = Instant::now();
        let now = start + Duration::from_secs(1);
        sender.send(asked(END, start)).unwrap();
        sender.send(asked(START, now)).unwrap();
        sender.send(asked(END, now)).unwrap();
        assert_eq!(catch_up(asked(START, start), &waiting, now), START);
        // Only the late ones are gone.
        assert_eq!(waiting.try_iter().collect::<Vec<_>>(), [asked(END, now)]);
    }

    #[test]
    fn a_single_late_sound_still_plays() {
        let (_sender, waiting) = sync_channel(WAITING);
        let start = Instant::now();
        let now = start + Duration::from_secs(1);
        assert_eq!(catch_up(asked(START, start), &waiting, now), START);
    }

    #[test]
    fn sounds_in_time_all_play() {
        let (sender, waiting) = sync_channel(WAITING);
        let now = Instant::now();
        sender.send(asked(END, now)).unwrap();
        assert_eq!(catch_up(asked(START, now), &waiting, now), START);
        assert_eq!(waiting.try_iter().count(), 1);
    }
}
