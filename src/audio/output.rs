//! The audio thread. It owns the output, because opening and starting one
//! takes tens of milliseconds, and sleeps while nothing plays.

use super::mixer::{Bank, Mixer};
use super::packs::{Sound, SoundPack};
use super::power::{Power, Step};
use super::{SoundSender, WAITING, Waiting, catch_up};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Key sounds as the app controls them. Off by default: then there is no
/// thread, no output and no loaded pack.
#[derive(Default)]
pub struct Sounds {
    playing: Option<Playing>,
    /// Bits of the slider value, an `f32` from 0 to 1.
    volume: Arc<AtomicU32>,
}

struct Playing {
    pack: SoundPack,
    /// The thread ends when this and every copy of it are gone.
    sender: SoundSender,
    failed: Arc<AtomicBool>,
}

impl Sounds {
    /// Turns sound on with a pack, or off. `on_change` runs on the audio
    /// thread when `failed` changes.
    pub fn set(&mut self, pack: Option<SoundPack>, on_change: impl Fn() + Send + 'static) {
        if self.playing.as_ref().map(|playing| playing.pack) == pack {
            return;
        }
        self.playing = pack.map(|pack| {
            let (sender, sounds) = SoundSender::pair();
            let failed = Arc::new(AtomicBool::new(false));
            let thread = Thread {
                pack,
                volume: self.volume.clone(),
                failed: failed.clone(),
                on_change: Box::new(on_change),
            };
            let started = std::thread::Builder::new()
                .name("key-sounds".into())
                .spawn(move || thread.run(&sounds));
            if started.is_err() {
                failed.store(true, Ordering::Relaxed);
            }
            Playing {
                pack,
                sender,
                failed,
            }
        });
    }

    pub fn set_volume(&self, volume: f64) {
        self.volume
            .store((volume as f32).to_bits(), Ordering::Relaxed);
    }

    pub fn play(&self, sound: Sound) {
        if let Some(playing) = &self.playing {
            playing.sender.play(sound);
        }
    }

    /// For another thread that plays sounds, while sound is on.
    pub fn sender(&self) -> Option<SoundSender> {
        self.playing.as_ref().map(|playing| playing.sender.clone())
    }

    /// Whether the last try found no usable output.
    pub fn failed(&self) -> bool {
        let playing = self.playing.as_ref();
        playing.is_some_and(|playing| playing.failed.load(Ordering::Relaxed))
    }
}

struct Thread {
    pack: SoundPack,
    volume: Arc<AtomicU32>,
    failed: Arc<AtomicBool>,
    on_change: Box<dyn Fn() + Send>,
}

impl Thread {
    fn run(&self, sounds: &Receiver<Waiting>) {
        // Open now, so that the first sound is not later than others.
        let mut power = Power::new(Instant::now());
        let mut output = self.open();
        self.set_failed(output.is_none());
        if output.is_none() {
            power.on_error();
        }
        loop {
            let sound = match power.wait(Instant::now()) {
                None => sounds.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(limit) => sounds.recv_timeout(limit),
            };
            if let Some(error) = output.as_ref().and_then(Output::lost) {
                log_once(error);
                output = None;
                power.on_error();
            }
            let sound = match sound {
                Ok(first) => catch_up(first, sounds, Instant::now()),
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(open) = &output {
                        match open.stream.pause() {
                            Ok(()) => power.pause(),
                            Err(error) => {
                                log_once(error.kind());
                                output = None;
                                power.on_error();
                            }
                        }
                    }
                    continue;
                }
            };
            let step = power.on_sound(Instant::now());
            if step == Step::OpenAndPlay {
                output = self.open();
            }
            let Some(open) = &output else {
                if step == Step::OpenAndPlay {
                    self.set_failed(true);
                }
                power.on_error();
                continue;
            };
            // Before the start, so that the sound is in the first buffer. There
            // is always room, unless the output stopped asking for samples.
            let played = match (open.sounds.try_send(sound), &step) {
                (Err(_), _) => Err(ErrorKind::StreamInvalidated),
                (Ok(()), Step::Nothing) => continue,
                (Ok(()), _) => open.stream.play().map_err(|error| error.kind()),
            };
            self.set_failed(played.is_err());
            if let Err(error) = played {
                log_once(error);
                output = None;
                power.on_error();
            }
        }
    }

    /// Opens the default output, paused.
    fn open(&self) -> Option<Output> {
        Output::open(self.pack, self.volume.clone())
            .inspect_err(|error| log_once(error.kind()))
            .ok()
    }

    fn set_failed(&self, failed: bool) {
        if self.failed.swap(failed, Ordering::Relaxed) != failed {
            (self.on_change)();
        }
    }
}

struct Output {
    stream: cpal::Stream,
    /// To the audio callback.
    sounds: SyncSender<Sound>,
    errors: Receiver<ErrorKind>,
}

impl Output {
    fn open(pack: SoundPack, volume: Arc<AtomicU32>) -> Result<Output, Error> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(ErrorKind::DeviceNotAvailable)?;
        let config = device.default_output_config()?.config();
        let bank = Bank::load(pack, config.sample_rate);
        let mut mixer = Mixer::new(bank, usize::from(config.channels), volume);
        let (sounds, waiting) = sync_channel(WAITING);
        let (error_sender, errors) = sync_channel(1);
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                while let Ok(sound) = waiting.try_recv() {
                    mixer.start(sound);
                }
                mixer.fill(out);
            },
            move |error: Error| {
                if ends_the_stream(error.kind()) {
                    let _ = error_sender.try_send(error.kind());
                }
            },
            None,
        )?;
        Ok(Output {
            stream,
            sounds,
            errors,
        })
    }

    /// Why the stream stopped working, if it did.
    fn lost(&self) -> Option<ErrorKind> {
        self.errors.try_recv().ok()
    }
}

/// A short gap, a move to the new default output, or a lower thread priority
/// leaves the stream working.
fn ends_the_stream(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
    )
}

/// Logs each kind of error once. The message of an error may name a device,
/// so it is left out.
fn log_once(kind: ErrorKind) {
    static LOGGED: Mutex<Vec<ErrorKind>> = Mutex::new(Vec::new());
    let mut logged = LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    if !logged.contains(&kind) {
        logged.push(kind);
        crate::log::error(&format!("audio: {kind:?}"));
    }
}
