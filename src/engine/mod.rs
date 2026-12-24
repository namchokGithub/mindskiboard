//! Input engines turn a key press into output for the target application,
//! independent of the OS input source. One engine exists at a time, created
//! for the active layout only.

mod chinese;
mod composer;
mod direct;
mod hangul;
mod japanese;
mod korean_words;
mod rime;
mod romaja;

use crate::config::{self, Keymap, Settings};
use crate::keyboard::Key;
use crate::packs::{self, Location, PackError};
use chinese::Chinese;
pub use composer::PAGE_UNITS;
use composer::{Composer, Converter, Style};
use direct::Direct;
use hangul::Hangul;
use japanese::Japanese;
use korean_words::Words;
use rime::Rime;
use romaja::Romaja;

/// What to deliver for one key press. Text is never logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Unicode text inserted independent of the OS input source.
    Text(String),
    /// A physical key stroke (shortcuts, editing and navigation keys).
    Key(Key),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EngineModifiers {
    /// Shift latched on screen or held physically.
    pub shift: bool,
    /// Local Caps Lock latch.
    pub caps_lock: bool,
    /// Ctrl, Alt or Cmd/Win latched or held: the press is a shortcut.
    pub shortcut: bool,
}

/// Where unfinished text is shown while a composition is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Composition {
    #[default]
    None,
    /// In the target itself (Hangul): it may still be replaced there.
    Inline,
    /// Only in the candidate panel: the target has received nothing.
    Panel,
    /// As `Inline`, and the panel offers words. Only Down belongs to it.
    Suggested,
    /// As `Suggested`, while the keys choose a word in the panel.
    Choosing,
}

impl Composition {
    /// Whether the open text is in the target, where it may be replaced.
    pub fn in_target(self) -> bool {
        matches!(self, Self::Inline | Self::Suggested | Self::Choosing)
    }

    /// Whether the panel takes the keys that otherwise edit the target.
    pub fn takes_keys(self) -> bool {
        matches!(self, Self::Panel | Self::Choosing)
    }
}

/// What the candidate panel shows. Never log it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PanelView {
    /// Text already chosen.
    pub picked: String,
    /// The part of the reading being converted.
    pub active: String,
    /// The reading after the active part.
    pub rest: String,
    /// The current page only.
    pub candidates: Vec<String>,
    /// Index in the page.
    pub highlighted: Option<usize>,
    pub has_previous: bool,
    pub has_next: bool,
    /// Whether the active part can be shortened or lengthened.
    pub can_resize: bool,
}

/// A click in the candidate panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// Index in the page.
    Pick(usize),
    PreviousPage,
    NextPage,
    Shorten,
    Lengthen,
}

pub trait InputEngine {
    fn press(&mut self, key: Key, modifiers: EngineModifiers) -> Vec<Output>;
    /// Whether Caps Lock is a local latch for this engine. Otherwise the
    /// physical Caps Lock key is sent to the OS input source.
    fn local_caps_lock(&self) -> bool {
        false
    }
    /// Whether local Caps Lock acts as Shift for every key, not only letters.
    fn caps_as_shift(&self) -> bool {
        false
    }
    /// Ends any composition: text shown in the target stays there, text shown
    /// only in the panel is discarded.
    fn reset(&mut self) {}
    fn composition(&self) -> Composition {
        Composition::None
    }
    /// Whether typing relies on the matching OS input source or IME.
    fn uses_os_source(&self) -> bool {
        false
    }
    fn panel(&self) -> Option<PanelView> {
        None
    }
    fn act(&mut self, _action: PanelAction) -> Vec<Output> {
        Vec::new()
    }
    /// Whether unfinished text needs the candidate panel.
    fn uses_panel(&self) -> bool {
        false
    }
    /// Uses other key labels from now on; an open composition stays.
    fn set_keys(&mut self, _keymap: &Keymap) {}
    /// Whether typing `key` turns the on-screen Shift off again.
    fn shift_once(&self, _key: Key) -> bool {
        false
    }
    /// Room for one row of candidates, in half-width cells.
    fn set_page_units(&mut self, _units: usize) {}
    /// Reports whether the output of the last `press` or `act` was delivered.
    /// After `false`, a panel composition is shown again as it was.
    fn settle(&mut self, _delivered: bool) {}
}

/// Whether the engine for this layout reads a language pack. Loading takes a
/// moment, so at launch it waits until the window is shown.
pub fn needs_pack(layout_id: &str, key_code_output: bool) -> bool {
    !key_code_output && ["japanese", "chinese"].contains(&layout_id)
}

/// Whether the engine for this layout works alone, but offers words when their
/// pack is installed. They load after the launch too.
pub fn offers_words(layout_id: &str, settings: &Settings) -> bool {
    !settings.key_code_output
        && layout_id == "korean"
        && settings.korean_romaja
        && settings.korean_suggestions
}

/// Stands in for an engine that is not loaded: physical keys go to the OS
/// input source and IME.
pub fn passthrough() -> Box<dyn InputEngine> {
    Box::new(Passthrough)
}

/// Creates the engine for `keymap`, reading its language pack from `packs`.
/// Compatibility mode (`key_code_output`) and a language without a usable pack
/// pass physical keys through to the OS; the second also returns a notice for
/// the user.
pub fn for_layout(
    keymap: &Keymap,
    settings: &Settings,
    packs: Option<&Location>,
) -> (Box<dyn InputEngine>, Option<String>) {
    if settings.key_code_output {
        return (passthrough(), None);
    }
    match keymap.id.as_str() {
        "english" | "thai" => (Box::new(Direct::new(keymap)), None),
        "korean" if settings.korean_romaja => {
            let words = settings.korean_suggestions.then(|| load_korean(packs));
            let words = words.and_then(Result::ok);
            (Box::new(Romaja::new(&config::latin_keymap(), words)), None)
        }
        "korean" => (Box::new(Hangul::new(keymap)), None),
        "japanese" => composer(keymap, Style::Japanese, "Japanese", load_japanese(packs)),
        "chinese" => composer(keymap, Style::Chinese, "Chinese", load_chinese(packs)),
        _ => (passthrough(), None),
    }
}

fn composer(
    keymap: &Keymap,
    style: Style,
    language: &str,
    converter: Result<Box<dyn Converter>, PackError>,
) -> (Box<dyn InputEngine>, Option<String>) {
    match converter {
        Ok(converter) => (Box::new(Composer::new(keymap, style, converter)), None),
        Err(error) => (
            passthrough(),
            Some(format!(
                "The {language} language pack {error}. {language} uses the OS input source."
            )),
        ),
    }
}

fn load_japanese(packs: Option<&Location>) -> Result<Box<dyn Converter>, PackError> {
    let packs = packs.ok_or(PackError::Missing)?;
    let files = packs::read(&packs.root, packs::JAPANESE)?;
    Ok(Box::new(Japanese::load(&files)?))
}

fn load_chinese(packs: Option<&Location>) -> Result<Box<dyn Converter>, PackError> {
    let packs = packs.ok_or(PackError::Missing)?;
    // librime maps the files itself: this only checks them first.
    packs::read(&packs.root, packs::CHINESE)?;
    let user = packs.user.as_deref().ok_or(PackError::Failed)?;
    let rime = Rime::open(&packs.library, &packs.root.join("chinese"), user)?;
    Ok(Box::new(Chinese::new(rime)))
}

fn load_korean(packs: Option<&Location>) -> Result<Words, PackError> {
    let packs = packs.ok_or(PackError::Missing)?;
    let mut files = packs::read(&packs.root, packs::KOREAN)?;
    Words::load(files.swap_remove(0))
}

struct Passthrough;

impl InputEngine for Passthrough {
    fn press(&mut self, key: Key, _modifiers: EngineModifiers) -> Vec<Output> {
        vec![Output::Key(key)]
    }

    fn uses_os_source(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{EngineModifiers, Output, PanelAction, for_layout, needs_pack};
    use crate::config::{LAYOUT_IDS, Settings, load_keymap};
    use crate::keyboard::Key;
    use crate::packs::Location;
    use std::path::Path;

    /// Needs `scripts/fetch-packs.sh target/debug`.
    #[test]
    fn japanese_types_kanji_from_its_pack() {
        let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/mindskiboard");
        let packs = Location::beside(&build).unwrap();
        let keymap = load_keymap(Path::new(""), "japanese").0;
        let (mut engine, notice) = for_layout(&keymap, &Settings::default(), Some(&packs));
        if let Some(notice) = notice {
            eprintln!("skipped: {notice}");
            return;
        }
        use Key::*;
        for key in [N, I, H, O, N, G, O, Space] {
            assert_eq!(engine.press(key, EngineModifiers::default()), []);
        }
        assert_eq!(engine.panel().unwrap().candidates[0], "日本語");
        assert_eq!(
            engine.press(Enter, EngineModifiers::default()),
            [Output::Text("日本語".into())]
        );
    }

    #[test]
    fn chinese_types_sentences_from_its_pack() {
        let _turn = super::rime::tests::turn();
        let Some(packs) = super::rime::tests::installed("engine") else {
            return;
        };
        use Key::*;
        let keymap = load_keymap(Path::new(""), "chinese").0;
        let plain = EngineModifiers::default();
        let (mut engine, notice) = for_layout(&keymap, &Settings::default(), Some(&packs));
        assert_eq!(notice, None);
        let mut type_keys = |keys: &[Key]| {
            keys.iter()
                .flat_map(|key| engine.press(*key, plain))
                .collect::<Vec<_>>()
        };
        let text = |text: &str| vec![Output::Text(text.into())];
        assert_eq!(type_keys(&[N, I, H, A, O, Space]), text("你好"));
        assert_eq!(type_keys(&[N, I, H, A, O, Enter]), text("nihao"));
        assert_eq!(type_keys(&[N, I, H, A, O, Comma]), text("你好，"));
        assert_eq!(type_keys(&[X, I, Quote, A, N, Space]), text("西安"));
        // The first word, then the rest of the sentence.
        type_keys(&[W, O, D, E, S, H, O, U, J, I, M, E, I, D, I, A, N, L, E]);
        let view = engine.panel().unwrap();
        let index = view.candidates.iter().position(|c| c == "我的").unwrap();
        assert_eq!(engine.act(PanelAction::Pick(index)), []);
        assert_eq!(engine.panel().unwrap().picked, "我的");
        assert_eq!(engine.press(Space, plain), text("我的手机没电了"));
        drop(engine);
        std::fs::remove_dir_all(packs.user.unwrap()).unwrap();
    }

    #[test]
    fn compatibility_mode_routes_every_layout_through_the_os() {
        let compatibility = Settings {
            key_code_output: true,
            ..Default::default()
        };
        for id in LAYOUT_IDS {
            let keymap = load_keymap(Path::new(""), id).0;
            let own_engine = ["english", "thai", "korean"].contains(&id);
            // No packs here: these languages fall back to the OS and say so.
            let (engine, notice) = for_layout(&keymap, &Settings::default(), None);
            assert_eq!(engine.uses_os_source(), !own_engine, "{id}");
            assert_eq!(notice.is_some(), needs_pack(id, false), "{id}");

            let (engine, notice) = for_layout(&keymap, &compatibility, None);
            assert!(engine.uses_os_source(), "{id}");
            assert_eq!(notice, None, "{id}");
        }
    }

    #[test]
    fn only_languages_with_a_pack_load_late() {
        assert!(needs_pack("japanese", false));
        assert!(needs_pack("chinese", false));
        assert!(!needs_pack("japanese", true));
        assert!(!needs_pack("korean", false));
    }
}
