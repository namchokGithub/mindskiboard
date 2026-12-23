use super::*;
use crate::config::load_keymap;
use std::path::Path;

/// Fixed dictionary; characters are fed as they are, except that `finish`
/// turns a trailing "n" into ん.
struct Fake {
    style: Style,
    last: Vec<(&'static str, usize)>,
}

impl Converter for Fake {
    fn feed(&mut self, reading: &mut String, c: char) {
        // Tests type Japanese with single letters.
        reading.push(match (self.style, c) {
            (Style::Japanese, 'k') => 'き',
            (Style::Japanese, 'o') => 'の',
            (Style::Japanese, 'u') => 'う',
            (Style::Japanese, 'h') => 'は',
            _ => c,
        });
    }
    fn finish(&mut self, reading: &mut String) {
        if self.style == Style::Japanese && reading.ends_with('n') {
            reading.pop();
            reading.push('ん');
        }
    }
    fn convert(&mut self, reading: &str, range: Option<usize>) -> Vec<String> {
        let part: String = match range {
            Some(range) => reading.chars().take(range).collect(),
            None => reading.to_owned(),
        };
        self.last = match part.as_str() {
            "nihao" => vec![("你好", 5), ("你", 2), ("尼", 2)],
            "hao" => vec![("好", 3), ("号", 3)],
            "きのうは" => vec![("機能は", 12), ("昨日は", 12), ("きのうは", 12)],
            "きのう" => vec![("昨日", 9), ("機能", 9)],
            "は" => vec![("は", 3), ("葉", 3)],
            "ほん" | "ん" => vec![("本", part.len())],
            _ => Vec::new(),
        };
        self.last.iter().map(|(text, _)| (*text).into()).collect()
    }
    fn pick(&mut self, index: usize) -> Option<(String, usize)> {
        self.last
            .get(index)
            .map(|(text, used)| ((*text).into(), *used))
    }
}

fn composer(style: Style) -> Composer {
    let id = match style {
        Style::Japanese => "japanese",
        Style::Chinese => "chinese",
    };
    let keymap = load_keymap(Path::new(""), id).0;
    let last = Vec::new();
    Composer::new(&keymap, style, Box::new(Fake { style, last }))
}

fn text(text: &str) -> Vec<Output> {
    vec![Output::Text(text.into())]
}

const PLAIN: EngineModifiers = EngineModifiers {
    shift: false,
    caps_lock: false,
    shortcut: false,
};
const SHIFT: EngineModifiers = EngineModifiers {
    shift: true,
    ..PLAIN
};
const CONTROL: EngineModifiers = EngineModifiers {
    shortcut: true,
    ..PLAIN
};

/// Presses keys and returns the output of the last one; the others send nothing.
fn press(engine: &mut Composer, keys: &[Key]) -> Vec<Output> {
    let (last, first) = keys.split_last().unwrap();
    for key in first {
        assert_eq!(engine.press(*key, PLAIN), Vec::new(), "{key:?}");
    }
    engine.press(*last, PLAIN)
}

fn nihao() -> Composer {
    let mut engine = composer(Style::Chinese);
    press(&mut engine, &[Key::N, Key::I, Key::H, Key::A, Key::O]);
    engine
}

fn kinouha() -> Composer {
    let mut engine = composer(Style::Japanese);
    press(&mut engine, &[Key::K, Key::O, Key::U, Key::H]);
    engine
}

fn view(engine: &Composer) -> PanelView {
    engine.panel().unwrap()
}

#[test]
fn letters_open_the_panel_and_send_nothing() {
    let mut engine = composer(Style::Chinese);
    assert_eq!(press(&mut engine, &[Key::N, Key::I]), Vec::new());
    assert_eq!(engine.composition(), Composition::Panel);
    assert_eq!(view(&engine).active, "ni");
}

#[test]
fn space_picks_the_highlighted_candidate() {
    let mut engine = nihao();
    assert_eq!(press(&mut engine, &[Key::Space]), text("你好"));
    assert_eq!(engine.composition(), Composition::None);
    assert_eq!(engine.panel(), None);
}

#[test]
fn digit_picks_part_then_the_rest() {
    let mut engine = nihao();
    assert_eq!(press(&mut engine, &[Key::Digit2]), Vec::new());
    let shown = view(&engine);
    assert_eq!((&*shown.picked, &*shown.active), ("你", "hao"));
    assert_eq!(press(&mut engine, &[Key::Digit2]), text("你号"));
}

#[test]
fn digit_without_a_candidate_does_nothing() {
    let mut engine = nihao();
    assert_eq!(press(&mut engine, &[Key::Digit9]), Vec::new());
    assert_eq!(view(&engine).active, "nihao");
}

#[test]
fn backspace_undoes_a_pick_then_deletes_a_letter() {
    let mut engine = nihao();
    press(&mut engine, &[Key::Digit2, Key::Backspace]);
    assert_eq!(view(&engine).active, "nihao");
    press(&mut engine, &[Key::Backspace]);
    assert_eq!(view(&engine).active, "niha");
}

#[test]
fn deleting_the_last_letter_closes_the_panel() {
    let mut engine = composer(Style::Chinese);
    press(&mut engine, &[Key::N, Key::Backspace]);
    assert_eq!(engine.composition(), Composition::None);
}

#[test]
fn enter_commits_letters() {
    let mut engine = nihao();
    assert_eq!(
        press(&mut engine, &[Key::Digit2, Key::Enter]),
        text("你hao")
    );
}

#[test]
fn escape_cancels_without_output() {
    let mut engine = nihao();
    assert_eq!(press(&mut engine, &[Key::Escape]), Vec::new());
    assert_eq!(engine.composition(), Composition::None);
}

#[test]
fn arrows_move_the_highlight_and_stop_at_the_ends() {
    let mut engine = nihao();
    press(&mut engine, &[Key::Left]);
    assert_eq!(view(&engine).highlighted, Some(0));
    press(&mut engine, &[Key::Right, Key::Right, Key::Right]);
    assert_eq!(view(&engine).highlighted, Some(2));
}

#[test]
fn punctuation_picks_everything_first() {
    assert_eq!(press(&mut nihao(), &[Key::Comma]), text("你好，"));
    let mut engine = nihao();
    assert_eq!(
        press(&mut engine, &[Key::Right, Key::Period]),
        text("你好。")
    );
}

#[test]
fn shifted_letter_commits_then_types_latin() {
    assert_eq!(nihao().press(Key::A, SHIFT), text("你好A"));
    let caps = EngineModifiers {
        caps_lock: true,
        ..PLAIN
    };
    assert_eq!(composer(Style::Chinese).press(Key::A, caps), text("A"));
}

#[test]
fn space_without_candidates_commits_letters() {
    let mut engine = composer(Style::Chinese);
    assert_eq!(
        press(&mut engine, &[Key::X, Key::Q, Key::Z, Key::Space]),
        text("xqz")
    );
}

#[test]
fn reading_stops_growing_at_the_limit() {
    for style in [Style::Chinese, Style::Japanese] {
        let mut engine = composer(style);
        press(&mut engine, &[Key::H; 100]);
        assert_eq!(view(&engine).active.chars().count(), READING_LIMIT);
    }
}

/// Romaji at the limit must still become kana, or the whole reading loses its
/// candidates; a stream of consonants must still stop.
#[test]
fn unfinished_romaji_is_completed_at_the_limit() {
    let mut engine = composer(Style::Japanese);
    press(&mut engine, &[Key::H; READING_LIMIT - 1]);
    // The fake leaves "s" as it is, like a consonant without its vowel.
    press(&mut engine, &[Key::S, Key::H]);
    assert!(view(&engine).active.ends_with("sは"));
    press(&mut engine, &[Key::H]);
    assert_eq!(view(&engine).active.chars().count(), READING_LIMIT + 1);
    let mut engine = composer(Style::Japanese);
    press(&mut engine, &[Key::S; 100]);
    assert!(view(&engine).active.chars().count() <= READING_LIMIT + 4);
}

#[test]
fn failed_delivery_restores_the_composition() {
    let mut engine = nihao();
    press(&mut engine, &[Key::Digit2, Key::Digit1]);
    engine.settle(false);
    let shown = view(&engine);
    assert_eq!((&*shown.picked, &*shown.active), ("你", "hao"));
    assert_eq!(shown.candidates, ["好", "号"]);

    let mut engine = nihao();
    press(&mut engine, &[Key::Comma]);
    engine.settle(false);
    assert_eq!(view(&engine).active, "nihao");
}

#[test]
fn settled_text_is_forgotten() {
    let mut engine = nihao();
    press(&mut engine, &[Key::Space]);
    engine.settle(true);
    engine.settle(false);
    assert_eq!(engine.composition(), Composition::None);
}

#[test]
fn a_failed_key_outside_a_commit_changes_nothing() {
    let mut engine = nihao();
    engine.settle(false);
    assert_eq!(view(&engine).active, "nihao");
}

#[test]
fn idle_editing_keys_stay_physical() {
    for style in [Style::Chinese, Style::Japanese] {
        for key in [
            Key::Enter,
            Key::Left,
            Key::Space,
            Key::Backspace,
            Key::Escape,
            Key::Tab,
            Key::Numpad1,
        ] {
            assert_eq!(composer(style).press(key, PLAIN), [Output::Key(key)]);
        }
    }
}

#[test]
fn unused_keys_are_swallowed_while_composing() {
    let mut engine = nihao();
    for key in [Key::Tab, Key::Home, Key::End, Key::Delete, Key::Numpad1] {
        assert_eq!(engine.press(key, PLAIN), Vec::new(), "{key:?}");
    }
    assert_eq!(view(&engine).active, "nihao");
}

#[test]
fn function_keys_and_shortcuts_pass_and_keep_the_composition() {
    let mut engine = nihao();
    assert_eq!(engine.press(Key::C, CONTROL), [Output::Key(Key::C)]);
    assert_eq!(engine.press(Key::F5, PLAIN), [Output::Key(Key::F5)]);
    assert_eq!(view(&engine).active, "nihao");
}

#[test]
fn quotes_alternate_and_separate_syllables() {
    let mut engine = composer(Style::Chinese);
    assert_eq!(engine.press(Key::Quote, SHIFT), text("“"));
    assert_eq!(engine.press(Key::Quote, SHIFT), text("”"));
    assert_eq!(engine.press(Key::Quote, PLAIN), text("‘"));
    press(&mut engine, &[Key::X, Key::I, Key::Quote, Key::A]);
    assert_eq!(view(&engine).active, "xi'a");
}

#[test]
fn a_page_holds_nine_or_what_fits() {
    assert_eq!(page_end(&vec!["好".to_owned(); 10], 0, PAGE_UNITS), 9);
    assert_eq!(page_end(&vec!["好".repeat(40); 2], 0, PAGE_UNITS), 1);
    assert_eq!(page_end(&[], 0, PAGE_UNITS), 0);
}

#[test]
fn pages_turn_both_ways() {
    let mut engine = nihao();
    engine.candidates = (0..25).map(|i| i.to_string()).collect();
    engine.press(Key::Down, PLAIN);
    engine.press(Key::PageDown, PLAIN);
    assert_eq!(view(&engine).candidates[0], "18");
    assert!(!view(&engine).has_next);
    engine.press(Key::Down, PLAIN);
    assert_eq!(view(&engine).candidates[0], "18");
    engine.press(Key::Left, PLAIN);
    let shown = view(&engine);
    assert_eq!((&*shown.candidates[0], shown.highlighted), ("9", Some(8)));
    engine.act(PanelAction::PreviousPage);
    assert_eq!(view(&engine).candidates[0], "0");
    assert!(!view(&engine).has_previous);
}

#[test]
fn enter_before_space_commits_kana() {
    assert_eq!(press(&mut kinouha(), &[Key::Enter]), text("きのうは"));
}

#[test]
fn trailing_n_is_settled_on_commit_and_on_space() {
    let mut engine = composer(Style::Japanese);
    assert_eq!(press(&mut engine, &[Key::N, Key::Enter]), text("ん"));
    press(&mut engine, &[Key::N, Key::Space]);
    assert_eq!(press(&mut engine, &[Key::Enter]), text("本"));
}

#[test]
fn space_converts_then_moves_on_and_wraps() {
    let mut engine = kinouha();
    assert_eq!(view(&engine).highlighted, None);
    for expected in [0, 1, 2, 0] {
        assert_eq!(press(&mut engine, &[Key::Space]), Vec::new());
        assert_eq!(view(&engine).highlighted, Some(expected));
    }
}

#[test]
fn enter_after_space_picks() {
    assert_eq!(
        press(&mut kinouha(), &[Key::Space, Key::Space, Key::Enter]),
        text("昨日は")
    );
}

#[test]
fn digits_join_the_reading_before_space_and_pick_after() {
    let mut engine = kinouha();
    press(&mut engine, &[Key::Digit1]);
    assert_eq!(view(&engine).active, "きのうは1");
    assert_eq!(
        press(&mut kinouha(), &[Key::Space, Key::Digit2]),
        text("昨日は")
    );
}

#[test]
fn shorter_range_picks_in_parts() {
    let mut engine = kinouha();
    press(&mut engine, &[Key::Space]);
    assert_eq!(engine.press(Key::Left, SHIFT), Vec::new());
    let shown = view(&engine);
    assert_eq!((&*shown.active, &*shown.rest), ("きのう", "は"));
    press(&mut engine, &[Key::Digit1]);
    let shown = view(&engine);
    assert_eq!((&*shown.picked, &*shown.active), ("昨日", "は"));
    assert_eq!(shown.highlighted, Some(0));
    assert_eq!(press(&mut engine, &[Key::Enter]), text("昨日は"));
}

#[test]
fn range_stays_between_one_and_all() {
    let mut engine = kinouha();
    for _ in 0..9 {
        engine.act(PanelAction::Shorten);
    }
    assert_eq!(view(&engine).active, "き");
    for _ in 0..9 {
        engine.act(PanelAction::Lengthen);
    }
    assert_eq!(view(&engine).active, "きのうは");
}

#[test]
fn escape_and_backspace_return_to_the_reading_first() {
    let mut engine = kinouha();
    engine.act(PanelAction::Shorten);
    press(&mut engine, &[Key::Digit1, Key::Escape]);
    let shown = view(&engine);
    assert_eq!((&*shown.active, shown.highlighted), ("きのうは", None));
    press(&mut engine, &[Key::Space, Key::Backspace]);
    assert_eq!(view(&engine).active, "きのうは");
    press(&mut engine, &[Key::Backspace]);
    assert_eq!(view(&engine).active, "きのう");
    press(&mut engine, &[Key::Escape]);
    assert_eq!(engine.composition(), Composition::None);
}

#[test]
fn a_letter_after_space_commits_and_starts_again() {
    let mut engine = kinouha();
    assert_eq!(press(&mut engine, &[Key::Space, Key::H]), text("機能は"));
    assert_eq!(view(&engine).active, "は");
    assert_eq!(view(&engine).highlighted, None);
    engine.settle(false);
    let shown = view(&engine);
    assert_eq!((&*shown.active, shown.highlighted), ("きのうは", Some(0)));
}

#[test]
fn japanese_punctuation_joins_the_reading_or_types() {
    let mut engine = kinouha();
    press(&mut engine, &[Key::Comma, Key::Minus]);
    assert_eq!(view(&engine).active, "きのうは、ー");
    assert_eq!(
        press(&mut kinouha(), &[Key::Space, Key::Period]),
        text("機能は。")
    );
    assert_eq!(
        composer(Style::Japanese).press(Key::Period, PLAIN),
        text("。")
    );
}

#[test]
fn clicking_a_candidate_works_before_space() {
    let mut engine = kinouha();
    assert_eq!(engine.act(PanelAction::Pick(1)), text("昨日は"));
    assert_eq!(engine.act(PanelAction::Pick(1)), Vec::new());
}

#[test]
fn kana_keys_type_kana_and_keep_the_open_text() {
    let mut engine = kinouha();
    engine.set_keys(&crate::config::kana_keymap());
    // ち, then small っ with Shift.
    press(&mut engine, &[Key::A]);
    assert_eq!(engine.press(Key::Z, SHIFT), Vec::new());
    assert_eq!(view(&engine).active, "きのうはちっ");

    let mut engine = composer(Style::Japanese);
    engine.set_keys(&crate::config::kana_keymap());
    assert_eq!(press(&mut engine, &[Key::A]), Vec::new());
    assert_eq!(engine.composition(), Composition::Panel);
    // Digits still pick a candidate after Space.
    engine.reset();
    press(&mut engine, &[Key::F, Key::Space]);
    assert_eq!(press(&mut engine, &[Key::Digit2]), text("葉"));
}

#[test]
fn a_narrow_panel_shows_fewer_candidates_and_the_highlight() {
    let mut engine = nihao();
    engine.candidates = (0..9).map(|_| "好好".to_owned()).collect();
    press(&mut engine, &[Key::Right; 5]);
    engine.set_page_units(24);
    let shown = view(&engine);
    assert_eq!((shown.candidates.len(), shown.highlighted), (3, Some(2)));
    engine.set_page_units(PAGE_UNITS);
    assert_eq!(view(&engine).highlighted, Some(5));
}

#[test]
fn quotes_open_again_after_a_failed_delivery_and_in_the_next_field() {
    let mut engine = composer(Style::Chinese);
    assert_eq!(engine.press(Key::Quote, SHIFT), text("“"));
    engine.settle(false);
    assert_eq!(engine.press(Key::Quote, SHIFT), text("“"));
    engine.settle(true);
    assert_eq!(engine.press(Key::Quote, SHIFT), text("”"));
    engine.settle(true);
    // Also when the quote commits an open composition.
    press(&mut engine, &[Key::N, Key::I, Key::H, Key::A, Key::O]);
    assert_eq!(engine.press(Key::Quote, SHIFT), text("你好“"));
    engine.settle(false);
    assert_eq!(view(&engine).active, "nihao");
    assert_eq!(engine.press(Key::Quote, SHIFT), text("你好“"));
    engine.settle(true);
    engine.reset();
    assert_eq!(engine.press(Key::Quote, SHIFT), text("“"));
}
