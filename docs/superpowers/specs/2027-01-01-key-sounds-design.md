# Key Sounds — Design

Date: 2027-01-01. Status: approved by the user on 2027-01-01. The user chose the kbsim sounds
("for now") and agreed to a design based on `cpal`. Points marked **(my call)** were
not discussed before.

## Intent

Typing should sound like a real keyboard, as it does in Jamozy: a sound when a
key goes down and another when it comes up. The sound settings already exist but
nothing plays yet.

## Goals

- Three sound packs, chosen in Settings, with volume and on/off.
- The same sounds for a click on the keyboard and, with Physical Keyboard
  Remapping on, for the physical keyboard.
- Typing never waits for sound, and a sound problem never stops typing.
- No work while nobody types. Idle CPU stays below 1% and memory below 100 MiB.
- Same behavior on Windows and macOS.

## Non-goals

- Sounds for the physical keyboard while remapping is off: the app does not see
  those keys, and will not start to listen for this.
- User-supplied sounds, a sound for each theme, choosing an output device, and
  sounds for windows, menus or notices.

## Anti-goals

- An update that suddenly makes noise.
- Keys logged, stored or sent anywhere because of sound.

## Approaches considered

| | Good | Bad |
|---|---|---|
| **`cpal` and a small mixer of our own (chosen)** | One code path for both OSes; can stop the device when idle | We write the mixer (add samples, apply volume) |
| `rodio` 0.23 or `kira` 0.12 | Mixer included | More than needed; both are layers above an audio backend |
| Native APIs: `AVAudioEngine` and XAudio2 | No new crate on macOS beyond bindings | Two implementations to keep equal, much more `unsafe` code |

`cpal` 0.18.2 is Apache-2.0. With its default features off it adds nine crates on
macOS (seven of them bindings or small helpers in the `objc2`, `block2`, `mach2`
family) and two on Windows, because the app already uses the others there.

## Evidence

Measured on 2027-01-01 with a throwaway program that played silence on the
development Mac (48 kHz stereo output). It is not the app, and Windows is not
measured.

| | Result |
|---|---|
| Find the device, then create the stream | 95 ms, then 19 ms |
| Start a paused stream until it asks for samples | 37–39 ms (49 ms the first time) |
| Pause it | 2–9 ms |
| Buffer | 512 frames, 11 ms |
| CPU of the process, stream open and silent | 0.11% |
| CPU of the process, stream paused | 0.003% |

The CPU of the system's own audio service is not included.

So opening and starting are too slow for the UI thread or the keyboard hook, and
a paused stream is close to free.

## Sounds

- 30 files from [kbsim](https://github.com/tplai/kbsim), commit `ba103f3b`. All 30
  files in Jamozy are byte-identical to it. They are mono, 44.1 kHz and
  0.05–0.13 s long.
- `scripts/sounds.sh` downloads them from that commit and converts them to raw
  16-bit samples in `assets/sounds/<pack>/`. Together they are 181 KB. They are
  embedded in the program, so it needs no MP3 decoder and no extra files.
  The script needs macOS (`afconvert`); its output is in git, as with the icons.

| Id | Name in Settings **(my call)** | Source | Files |
|---|---|---|---|
| `turquoise` (default) | Soft | Turquoise Tealio | 12 |
| `mxblack` | Deep | Cherry MX Black | 12 |
| `mxblue` | Clicky | Cherry MX Blue | 6 |

The names avoid other companies' trademarks in the interface. The sources are
named in the notices.

The packs differ in loudness: ordinary presses peak at about 0.2–0.3 (Turquoise) and
0.4–0.45 (the MX packs) of full scale. A fixed gain for each pack evens them out.

### Rights

The kbsim repository is MIT, and its license text ships with the app. It does not
say who recorded the sounds, and a public question about that (kbsim issue #44,
2026-10-22) has no answer. The user accepted this risk for now. If the owner
objects, the files and the pack table are the only things to replace.

## Which key makes which sound

Ported from Jamozy:

| Keys | Press | Release |
|---|---|---|
| Backspace, Enter, Space | Their own sound; in `mxblue` rows 1, 3 and 4 | Their own; in `mxblue` the common one |
| Esc, F1–F12 | Row 0 | Common |
| Number row | Row 1 | Common |
| Tab to `\` | Row 2 | Common |
| Caps Lock to `'` | Row 3 | Common |
| Everything else, including Fn and the keypad | Row 4 | Common |

Keypad Enter sounds like Enter.

## When it plays

- **Click on the keyboard:** press sound on mouse down, release sound on mouse up,
  for every key including modifiers and Fn. The delayed repeats of a held key are
  silent, like a real switch.
- **Physical keyboard, remapping on:** the same, for typed and passed keys. The
  hook already reports each hardware key to `Router::track`, which ignores keys
  posted by other apps. OS auto-repeat is silent.
- **Protected windows:** `track` accepts no new press there, so physical keys are
  silent. macOS also hides the keys of password fields from the hook.
- macOS reports Caps Lock as one event, so its two sounds play together.
- Candidates, toolbar buttons and Settings are silent, with one exception: choosing
  a pack or releasing the volume slider plays one key as a sample, if sound is on.

## How it works

```text
UI thread (click) ─┐  try_send(Sound)                 try_send
                   ├────────────────> audio thread ─────────────> cpal callback
hook thread ───────┘  never waits     owns the stream             mixes 16 voices
```

New module `src/audio.rs` (with `audio/packs.rs` and `audio/mixer.rs`):

- `Sound` is a press or release of one of the classes above. **It is never a key.**
  The key-to-class step happens before the channel, so the audio side cannot know
  what was typed.
- `Sounds` is the handle that the UI and the `Router` share. `play` uses a bounded
  channel and drops the sound when it is full. It cannot block or fail.
- The **audio thread** opens the default output, starts the stream at the first
  sound, and pauses it five seconds after the last one. Then it sleeps until the
  next sound. No timer runs.
- The **callback** never allocates, locks or waits. It has 16 voices; a 17th
  sound replaces the oldest. It adds the voices, applies the volume and
  limits the result to full scale.
- Samples are converted once to the rate of the device, when the stream opens.
  Only the chosen pack is loaded.
- With sound off, the thread ends and the device and samples are released.

`Router` gets its own set of sounding keys. It cannot use the display set, which is
empty while "Show key presses" is off. The set drops auto-repeat and
matches releases to presses. It is cleared where the display set is cleared.

### Delay

The sound starts about one or two buffers after the press. The first sound after a
five-second pause is about 40 ms later than that on the development Mac.
Bluetooth headphones add their own delay, which the app cannot remove.

### Problems

| Case | Result |
|---|---|
| No output device, or it cannot be opened | Silent. Tried again at a later key press, at most every five seconds |
| Default output changes | The OS moves the stream; if it reports the stream as lost, the app opens a new one at the next key press |
| Short gaps in the audio (underrun) | Ignored |

Failures are written to the log once per kind, without key or device names. No notice
is shown in the main window; the Sound section of Settings says "No sound output
found".

## Settings

- New `key_sounds` (true/false, **off by default**) and `sound_pack`.
- `muted` is no longer used. Existing files have `muted: false` although nobody ever
  chose it, so honoring it would make the app loud after an update. It is still
  accepted when read and is not written again.
- `volume` stays as it is. The slider value is squared, because loudness is not
  linear to the ear.
- The toolbar button and the switch in Settings change `key_sounds`.
- The Sound section loses "Coming soon" and gets the pack choice.
- As with every new setting, an older version of the app cannot read the new file
  and falls back as it does today.

## Tests

Approval of this document includes these unit tests. None opens an audio device.

- Every `Key` has a press and a release sound in every pack, and the table above holds.
- Mixer: silence without voices, two sounds add up, the result stays in range, a
  17th voice replaces the oldest, volume 0 is silent, rate conversion keeps the
  length, mono goes to every channel.
- `Router`: one press sound while a key repeats, one release sound, none while the
  target is protected or remapping is off, and they work with "Show key presses" off.
- Pausing: the decision to start or pause, with the time passed in.
- Settings: an old file with `muted: false` stays silent; an unknown pack is rejected.

The user checks on both OSes: delay while typing fast, all three packs, volume,
on/off, unplugging headphones, sleep and wake, and CPU and memory with
`scripts/measure-*`. The Windows code cannot be compile-checked on this Mac while
the Rust target for Windows is not installed; almost all of the new code is shared.

## Documents to update

`THIRD_PARTY_NOTICES.md` (kbsim, and the new crates through `scripts/notices.py`),
`README.md`, `docs/REQUIREMENTS.md` (F7), `docs/PLAN.md`, `AGENTS.md`, `CHANGELOG.md`.

## Left to the builder

Names of private types, the exact pack gains, channel sizes, and how the 16 voices
are stored.
