//! When the output opens, plays and pauses. Pure, so that it can be tested
//! without a device.

use std::time::{Duration, Instant};

/// How long the output stays on after the last sound.
const IDLE: Duration = Duration::from_secs(5);
/// Opening takes a while, and a device may stay broken.
const RETRY: Duration = Duration::from_secs(5);

/// What a new sound needs before it can be heard.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Play,
    OpenAndPlay,
}

#[derive(Clone, Copy)]
enum Output {
    Closed,
    Paused,
    Playing { last_sound: Instant },
}

pub struct Power {
    output: Output,
    opened_at: Instant,
}

impl Power {
    /// The output was opened now, and does not play yet.
    pub fn new(now: Instant) -> Power {
        Power {
            output: Output::Paused,
            opened_at: now,
        }
    }

    pub fn on_sound(&mut self, now: Instant) -> Step {
        let step = match self.output {
            Output::Playing { .. } => Step::Nothing,
            Output::Paused => Step::Play,
            Output::Closed if now.duration_since(self.opened_at) < RETRY => return Step::Nothing,
            Output::Closed => {
                self.opened_at = now;
                Step::OpenAndPlay
            }
        };
        self.output = Output::Playing { last_sound: now };
        step
    }

    /// The output did not open, or was lost.
    pub fn on_error(&mut self) {
        self.output = Output::Closed;
    }

    /// How long to wait for a sound before `pause`; `None` is forever.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        match self.output {
            Output::Playing { last_sound } => {
                Some(IDLE.saturating_sub(now.duration_since(last_sound)))
            }
            _ => None,
        }
    }

    pub fn pause(&mut self) {
        self.output = Output::Paused;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(seconds: f32) -> Duration {
        Duration::from_secs_f32(seconds)
    }

    #[test]
    fn the_first_sound_starts_and_later_ones_do_not() {
        let start = Instant::now();
        let mut power = Power::new(start);
        assert_eq!(power.on_sound(start), Step::Play);
        assert_eq!(power.on_sound(start + seconds(1.0)), Step::Nothing);
        power.pause();
        assert_eq!(power.on_sound(start + seconds(9.0)), Step::Play);
    }

    #[test]
    fn it_pauses_five_seconds_after_the_last_sound() {
        let start = Instant::now();
        let mut power = Power::new(start);
        assert_eq!(power.wait(start), None);
        power.on_sound(start);
        power.on_sound(start + seconds(3.0));
        assert_eq!(power.wait(start + seconds(3.0)), Some(seconds(5.0)));
        assert_eq!(power.wait(start + seconds(8.0)), Some(Duration::ZERO));
        power.pause();
        assert_eq!(power.wait(start + seconds(8.0)), None);
    }

    #[test]
    fn a_failed_device_is_tried_again_after_five_seconds() {
        let start = Instant::now();
        let mut power = Power::new(start);
        power.on_error();
        assert_eq!(power.on_sound(start + seconds(4.9)), Step::Nothing);
        assert_eq!(power.wait(start + seconds(4.9)), None);
        assert_eq!(power.on_sound(start + seconds(5.0)), Step::OpenAndPlay);
        power.on_error();
        assert_eq!(power.on_sound(start + seconds(9.9)), Step::Nothing);
        assert_eq!(power.on_sound(start + seconds(10.0)), Step::OpenAndPlay);
    }

    #[test]
    fn an_output_lost_later_opens_again_at_once() {
        let start = Instant::now();
        let mut power = Power::new(start);
        power.on_sound(start + seconds(60.0));
        power.on_error();
        assert_eq!(power.on_sound(start + seconds(61.0)), Step::OpenAndPlay);
    }
}
