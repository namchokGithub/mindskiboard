//! Japanese: osk-core romaji -> kana -> kanji with the pack in `data/ja`.

use ime_bench::{PAGE, print_memory, run};
use osk_core::ime::kana::{KanaComposer, KanaDict, MozcKanaDict};
use osk_core::ime::{Ime, KeyEvent};
use std::path::Path;
use std::time::Instant;

fn romaji_to_kana(romaji: &str) -> String {
    let mut composer = KanaComposer::default();
    let mut kana = String::new();
    // The closing space commits the reading and turns a trailing "n" into ん.
    for letter in romaji.chars().chain([' ']) {
        let event = KeyEvent {
            text: letter.to_string(),
            shift: false,
            time_ms: 0,
        };
        kana.extend(composer.feed_key(&event).commit);
    }
    kana
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/ja/kana");
    let read = |name: &str| {
        std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}; run fetch-data.sh"))
    };
    print_memory("before load");
    let start = Instant::now();
    let dict = MozcKanaDict::from_bytes(&read("mozc-kanji.bin"))
        .expect("dictionary decodes")
        .with_connection_bytes(&read("mozc-connection.bin"));
    println!("load: {:?} ({} readings)", start.elapsed(), dict.len());
    assert!(dict.has_connection(), "connection matrix decodes");
    print_memory("after load");
    run(include_str!("../../cases/ja.tsv"), |romaji| {
        let kana = romaji_to_kana(romaji);
        let mut candidates = dict.lookup(&kana, PAGE);
        // The panel always offers the reading itself.
        if !candidates.contains(&kana) {
            candidates.truncate(PAGE - 1);
            candidates.push(kana);
        }
        candidates
    });
    print_memory("after cases");
}
