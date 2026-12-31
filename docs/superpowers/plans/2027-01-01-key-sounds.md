# Key Sounds Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keys sound when they are pressed and released, on screen and with Physical Keyboard Remapping, with three packs, volume and on/off.

**Architecture:** The UI thread and the hook thread turn a key into a sound class and hand it to a bounded channel. An audio thread owns the `cpal` stream, starts it on demand and pauses it after five seconds. The stream's callback mixes preloaded samples.

**Tech Stack:** Rust 2024, Slint 1.19.1, new dependency `cpal` 0.18.2 (approved with the spec).

**Spec:** [docs/superpowers/specs/2027-01-01-key-sounds-design.md](../specs/2027-01-01-key-sounds-design.md) (approved 2027-01-01). Read all of it before Task 1.

## Global Constraints

- `cpal = { version = "=0.18.2", default-features = false }` is the only new direct dependency. No other package may change its version in `Cargo.lock`.
- `play` never blocks, waits or returns an error. The audio callback never allocates, locks or waits.
- The audio side receives a sound class, never a `Key`. Logs hold error kinds only: no key, device or app names.
- Key sounds are off by default, also for existing settings files.
- With sound off there is no audio thread, stream or loaded pack. With sound on, no timer runs while idle.
- Shared code only: nothing under `src/platform/` changes. Windows stays compile and runtime unverified until checked there.
- AGENTS.md: agents never launch the app and never commit unless the user asks. Each task ends with a checkpoint and a suggested message.
- Checkpoint commands: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets` (no warnings), `cargo test --locked`, `git diff --check`. No test opens an audio device. Use `#[allow(dead_code)]` for parts that a later task connects, and remove it in Task 6.

## Review Focus

1. **An existing settings file with `muted: false`.** The app must stay silent after the update. Test in Task 3 (`old_files_stay_silent`).
2. **A key held down.** One press sound and one release sound, on screen and physical. Tests in Task 4 (`a_held_key_sounds_once`); on-screen repeats do not pass the click handler.
3. **"Show key presses" off while sound is on.** Physical keys must still sound, and must not show. Test in Task 4 (`sound_does_not_need_shown_keys`).
4. **The output device disappears while typing.** Typing goes on, and at most one attempt to open every five seconds. Test in Task 5 (`a_failed_device_is_tried_again_after_five_seconds`).
5. **Very fast typing.** More sounds than voices or channel space: old voices are replaced, sounds are dropped, and the output stays in range. Tests in Task 2 (`a_new_sound_replaces_the_oldest`, `the_output_stays_in_range`) and Task 4 (`a_full_channel_drops_the_sound`).

---

### Task 1: Sounds and the key table

**Files:**
- Create: `scripts/sounds.sh`, `assets/sounds/{turquoise,mxblack,mxblue}/{press,release}/*.pcm`, `assets/sounds/LICENSE`, `src/audio.rs`, `src/audio/packs.rs`
- Modify: `.gitattributes` (`*.pcm binary`; create it if missing), `src/main.rs` (`mod audio;`)

**Interfaces:**
- Produces: `pub enum Class { Row0, Row1, Row2, Row3, Row4, Backspace, Enter, Space }` with `Class::of(key: Key) -> Class`.
- Produces: `pub enum Sound { Press(Class), Release(Class) }`, `Copy`, with `Sound::ALL: [Sound; 16]`.
- Produces: `pub enum SoundPack { Turquoise, MxBlack, MxBlue }` with `ALL` in this order, serde `rename_all = "lowercase"`, default `Turquoise`, `fn gain(self) -> f32` (2.8, 1.9, 1.8: an ordinary press then peaks near 0.8) and `fn samples(self, sound: Sound) -> &'static [u8]` (16-bit little endian, mono, 44,100 Hz, from `include_bytes!`).

- [ ] **Step 1: Write `scripts/sounds.sh`** in the style of `scripts/icons.sh`. It downloads the 30 files from `raw.githubusercontent.com/tplai/kbsim/ba103f3b0afa9dab80447aa2e7e2ed80b6bd80e4/src/assets/audio/`. It checks the SHA-256 of all files joined in the byte order of their paths (`LC_ALL=C sort`): `3da85ee021dffdb57f1f9d5762d7d336cdf62d21d0ae19b021ab8cadc0b7a2ac`. It converts with `afconvert -f WAVE -d LEI16` and writes only the sample data. `LICENSE` is `LICENSE.md` of the same commit.
- [ ] **Step 2: Run it.** Expected: 30 `.pcm` files, 180,692 bytes together.
- [ ] **Step 3: Write the failing tests** in `packs.rs`:
  - `rows_follow_the_keyboard`: Escape and F12 are `Row0`; Backquote, Digit1, Equal `Row1`; Tab, Q, Backslash `Row2`; CapsLock, A, Quote `Row3`; Z, Shift, Left, Delete, Numpad5 `Row4`; Backspace, Space, Enter their own; NumpadEnter is `Enter`.
  - `every_pack_has_every_sound`: for all packs and `Sound::ALL`, `samples` is not empty and has an even length.
  - `mxblue_uses_row_sounds_for_special_keys`: press Backspace equals `Row1`, Enter `Row3`, Space `Row4`; every release is the common one.
- [ ] **Step 4: Run them.** `cargo test --locked audio`. Expected: FAIL.
- [ ] **Step 5: Implement** `Class::of` and `samples` as `match` tables.
- [ ] **Step 6: Run them.** Expected: PASS.
- [ ] **Step 7: Checkpoint.** Suggested message: `feat(audio): add kbsim key sounds and the key table`

### Task 2: Mixer

**Files:**
- Create: `src/audio/mixer.rs`

**Interfaces:**
- Consumes: `Sound`, `SoundPack::{samples, gain}`.
- Produces: `Bank::load(pack: SoundPack, rate: u32) -> Bank`: every `Sound` as `f32` with the pack gain applied, converted to `rate` by linear interpolation.
- Produces: `Mixer::new(bank: Bank, channels: usize, volume: Arc<AtomicU32>)`, `Mixer::start(&mut self, sound: Sound)`, `Mixer::fill(&mut self, out: &mut [f32])` (interleaved). `volume` holds the bits of the slider value as `f32`; `fill` reads it once and squares it. 16 voices in a fixed array.

- [ ] **Step 1: Write the failing tests.** A private `Bank` constructor takes made-up samples.
  - `silent_without_voices`: `fill` overwrites a buffer of 1.0 with 0.0.
  - `sounds_add_up`: two sounds of constant 0.25 at volume 1 give 0.5, then 0.0 after their end.
  - `the_output_stays_in_range`: 16 sounds of 0.9 give exactly 1.0; of -0.9 give -1.0.
  - `a_new_sound_replaces_the_oldest`: after 17 starts, the first one no longer contributes.
  - `volume_is_squared_and_zero_is_silent`: 0.5 gives a quarter; 0 gives 0.0.
  - `mono_goes_to_every_channel`: 1, 2 and 6 channels; a voice continues correctly across two `fill` calls.
  - `conversion_keeps_the_length`: 44,100 samples become 48,000 at 48 kHz and 96,000 at 96 kHz, within one sample; at 44.1 kHz they stay equal.
- [ ] **Step 2: Run them.** `cargo test --locked mixer`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run them.** Expected: PASS.
- [ ] **Step 5: Checkpoint.** Suggested message: `feat(audio): add a small mixer for key sounds`

### Task 3: Settings

**Files:**
- Modify: `src/config.rs`, `src/config/tests.rs`

**Interfaces:**
- Consumes: `SoundPack`.
- Produces: `Settings::key_sounds: bool` (default `false`) and `Settings::sound_pack: SoundPack`, both `#[serde(default)]`. `muted` stays only so that older files load: `#[serde(default, skip_serializing)]`, with a comment that says why it is ignored.

`src/app/` still uses `muted` until Task 6, so the toolbar button works as before but is not saved between these tasks. Do not hand the app to the user before Task 6.

- [ ] **Step 1: Write the failing tests** in `config/tests.rs`:
  - `old_files_stay_silent`: a file with `"muted": false` and without `key_sounds` gives `key_sounds == false` and `Turquoise`.
  - `muted_is_not_written_again`: the serialized settings have no `muted`, and have `"sound_pack":"turquoise"`.
  - `an_unknown_sound_pack_is_rejected`: `"sound_pack": "loud"` fails to parse.
  - In `legacy_v1_settings_without_form_factor_defaults_to_compact`, replace the `muted` assertion with `!settings.key_sounds`.
- [ ] **Step 2: Run them.** `cargo test --locked config`. Expected: FAIL.
- [ ] **Step 3: Implement.** Also replace the outdated comment on `volume`.
- [ ] **Step 4: Run them.** Expected: PASS.
- [ ] **Step 5: Checkpoint.** Suggested message: `feat(config): add key sound settings, off by default`

### Task 4: Sounds of physical keys

**Files:**
- Modify: `src/audio.rs`, `src/input/mod.rs`

**Interfaces:**
- Produces: `#[derive(Clone)] pub struct SoundSender` with `SoundSender::pair() -> (SoundSender, Receiver<Sound>)` (`sync_channel` of 32) and `play(&self, sound: Sound)` (`try_send`, result ignored).
- Produces: `Router::set_sounds(&self, sounds: Option<SoundSender>)`.

`track` handles sound separately from display: its own `KeySet` of sounding keys, under the existing `shown` lock. A press needs `enabled` and `target_ok`, but not `show_keys`. The set is cleared in `release_shown`, without release sounds.

- [ ] **Step 1: Write the failing tests** in `input/mod.rs`:
  - `a_held_key_sounds_once`: `track(A, true)` three times, then `false`: exactly `Press(Row3)`, `Release(Row3)`.
  - `sound_does_not_need_shown_keys`: with `set_show_keys(false)`, a press sounds and `take_shown()` is empty.
  - `no_sound_when_protected_or_off`: nothing with `set_target_ok(false)`, with `set_enabled(false)`, or after `set_sounds(None)`.
  - `a_cleared_key_makes_no_release_sound`: press, `target_changed`, release: only the press.
  - `a_full_channel_drops_the_sound`: 40 presses and releases without a reader return, and 32 sounds are waiting.
- [ ] **Step 2: Run them.** `cargo test --locked input`. Expected: FAIL.
- [ ] **Step 3: Implement.** The existing display tests stay unchanged and pass.
- [ ] **Step 4: Run them.** Expected: PASS.
- [ ] **Step 5: Checkpoint.** Suggested message: `feat(input): report press and release sounds of physical keys`

### Task 5: Audio thread

**Files:**
- Create: `src/audio/output.rs`
- Modify: `src/audio.rs`, `Cargo.toml`, `Cargo.lock`

**Interfaces:**
- Consumes: `SoundSender::pair`, `Bank`, `Mixer`.
- Produces: `pub struct Sounds` (`Default` is off), owned by `State`:
  - `set(&mut self, pack: Option<SoundPack>, on_change: impl Fn() + Send + 'static)`: `Some` starts the thread, or restarts it for another pack; `None` ends it. The same pack again does nothing.
  - `set_volume(&self, volume: f64)`, `play(&self, sound: Sound)`, `sender(&self) -> Option<SoundSender>`.
  - `failed(&self) -> bool`: the last attempt to open found no usable output. `on_change` runs on the audio thread when this value changes.
- Private, pure: `struct Power` with `on_sound(now: Instant) -> Step`, `on_error(now)`, `wait(now) -> Option<Duration>`. `enum Step { Play, OpenAndPlay, Nothing }`. The idle time and the retry time are both five seconds.

Thread: open the default output once at the start, paused, so the first sound is not later than the others. Then wait for a sound: without a limit while paused, and for `Power::wait` while playing. A sound goes to the callback through a second `sync_channel(32)` **before** `play()`, so it is in the first buffer. All senders gone means the end; so `set(None)` also needs `Router::set_sounds(None)`, which Task 6 does. Dropping the stream and joining may take time: never join on the UI thread.

Stream: rate and channels of `default_output_config()`, samples `f32`, default buffer size. The error callback ignores `Xrun`, and a default device that the OS already replaced; any other kind marks the stream as lost, and the next sound opens a new one. Log each kind once per run as `audio: <kind>`, without the text of the device.

- [ ] **Step 1: Add `cpal`** to `[dependencies]` and run `cargo check`. Expected in `git diff Cargo.lock`: only added packages. If a version of an existing package changed, undo that change.
- [ ] **Step 2: Check the advisories** of `cpal` and the other added packages at rustsec.org. Expected: none that applies. Otherwise stop and report.
- [ ] **Step 3: Write the failing tests** for `Power`:
  - `the_first_sound_starts_and_later_ones_do_not`: `Play`, then `Nothing` one second later.
  - `it_pauses_five_seconds_after_the_last_sound`: sounds at 0 s and 3 s: `wait` at 3 s is 5 s, at 8 s is zero; while paused it is `None`.
  - `a_failed_device_is_tried_again_after_five_seconds`: after `on_error`, `Nothing` at 4.9 s and `OpenAndPlay` at 5 s.
- [ ] **Step 4: Run them.** `cargo test --locked audio`. Expected: FAIL.
- [ ] **Step 5: Implement `Power`, then the thread and `Sounds`.**
- [ ] **Step 6: Run them.** Expected: PASS.
- [ ] **Step 7: Checkpoint.** Suggested message: `feat(audio): play key sounds on a separate thread`

### Task 6: Connect the app and Settings

**Files:**
- Modify: `src/app/{state,mod,actions,settings_window}.rs`, `ui/main.slint`, `ui/settings.slint`

**Interfaces:**
- Consumes: everything above.
- Produces: `State::{sounds: Sounds, clicked: Option<Class>}`; `actions::apply_sounds(ui, settings_ui, state)`, which sets `Sounds`, its volume, `Router::set_sounds` and the windows from the settings; `actions::toggle_sound` replaces `toggle_mute`.
- Slint: `muted` becomes `sound-on` and `toggle-mute` becomes `toggle-sound` in both windows. `SettingsWindow` gets `sound-pack: int`, `sound-failed: bool` and `sound-pack-selected(int)`.

- [ ] **Step 1: Clicks.** At the start of `on_key_pressed`, once the action is known, play the press sound: the class of its key, of the modifier's key, or `Row4` for Fn. Remember the class in `clicked`. `on_key_released` takes `clicked` and plays the release sound. The repeat timer plays nothing.
- [ ] **Step 2: Settings changes.** Call `apply_sounds` at launch, from `toggle_sound`, from the pack choice and from "Reset to defaults". `volume-changed` calls only `set_volume`. `volume-committed` and the pack choice then play `Press(Row2)` if sound is on. `on_change` returns to the UI thread with `slint::invoke_from_event_loop` and updates `sound-failed`.
- [ ] **Step 3: Main window.** Accessible names "Turn sound off" and "Turn sound on"; tooltips stay "Sound: On" and "Sound: Off".
- [ ] **Step 4: Sound section.** Remove "Coming soon" and its text. In this order: the switch "Key sounds" with the description "Physical keys sound only while remapping is on."; the choice "Sound" with Soft, Deep and Clicky, using the control that the look modes use; "Volume". While `sound-on && sound-failed`, show the text "No sound output found."
- [ ] **Step 5: Remove every `#[allow(dead_code)]`** that Tasks 1–5 added. Expected: clippy without warnings, and `grep -rn "muted" src/app ui/main.slint` finds nothing.
- [ ] **Step 6: Look at the result** with the offscreen renderer in the scratchpad: the toolbar with sound on and off, and the Sound section in all four themes.
- [ ] **Step 7: Checkpoint.** Suggested message: `feat: play key sounds for clicks and remapped keys`

### Task 7: Notices and documents

**Files:**
- Modify: `THIRD_PARTY_NOTICES.md`, `README.md`, `docs/REQUIREMENTS.md`, `docs/PLAN.md`, `AGENTS.md`, `CHANGELOG.md`

- [ ] **Step 1: Notices.** Add kbsim (source, commit, MIT text, "converted to raw samples") by hand and run `scripts/notices.py`. Expected: `cpal` and each added crate for macOS and Windows is listed with its license text.
- [ ] **Step 2: Documents.** README: the settings example, the Sound settings, and that physical keys sound only with remapping. REQUIREMENTS F7 and the open question about provenance: kbsim, recording origin unconfirmed, risk accepted by the user on 2027-01-01. PLAN: remove the finished work; add the user checks of the spec and the open rights question. AGENTS: summary, tech stack, structure. CHANGELOG: an "Unreleased" entry that calls the feature not yet tested in the running app.
- [ ] **Step 3: Release build size.** Run `cargo build --release --locked` and compare the program with the one in the last package in `target/package`. Report both sizes.
- [ ] **Step 4: Checkpoint.** Suggested message: `docs: describe key sounds and credit kbsim`

## Final review

One fresh reviewer reads the whole diff against the spec and "Review Focus". Then hand over to the user, on both OSes:

1. Start with an existing settings file. Expected: no sound.
2. Turn sound on in the toolbar and click keys, also Shift and Fn. Expected: press and release sounds; one press sound while a key is held.
3. Type fast with remapping on, then off. Expected: sounds without a noticeable delay; silence when off.
4. Try the three packs and the volume, down to 0.
5. Unplug or switch headphones while typing, and let the computer sleep and wake. Expected: typing never stops; the sound comes back within a few key presses.
6. Run `scripts/measure-*` with sound on. Expected: idle CPU below 1%, memory at most 100 MiB.
