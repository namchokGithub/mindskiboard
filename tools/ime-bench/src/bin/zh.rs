//! Simplified Chinese: inputx-pinyin phrase lookup, then sentence composition.

use ime_bench::{PAGE, print_memory, run};
use inputx_pinyin::PinyinEngine;
use std::time::Instant;

fn main() {
    print_memory("before load");
    let start = Instant::now();
    let engine = PinyinEngine::new();
    let dict = engine.dict();
    println!("load: {:?} ({} entries)", start.elapsed(), dict.len());
    print_memory("after load");
    run(include_str!("../../cases/zh.tsv"), |pinyin| {
        let mut candidates = dict.lookup(pinyin);
        candidates.truncate(PAGE);
        for (_, sentence) in dict.top_k_compositions(pinyin, PAGE) {
            if candidates.len() < PAGE && !candidates.contains(&sentence) {
                candidates.push(sentence);
            }
        }
        candidates
    });
    print_memory("after cases");
}
