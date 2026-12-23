//! Shared measuring code: case files, memory, latency and accuracy report.

use std::process::{Command, id};
use std::time::{Duration, Instant};

/// Candidates requested per conversion: one page of a number-key panel.
pub const PAGE: usize = 9;
const ROUNDS: usize = 20;

/// Resident memory of this process in MB, if the OS tool reports it.
pub fn resident_mb() -> Option<f64> {
    let pid = id().to_string();
    let (output, unit) = if cfg!(windows) {
        let query = format!("(Get-Process -Id {pid}).WorkingSet64");
        let mut command = Command::new("powershell");
        (
            command.args(["-NoProfile", "-Command", &query]).output(),
            1.0,
        )
    } else {
        let mut command = Command::new("ps");
        (command.args(["-o", "rss=", "-p", &pid]).output(), 1024.0)
    };
    let text = String::from_utf8(output.ok()?.stdout).ok()?;
    Some(text.trim().parse::<f64>().ok()? * unit / (1024.0 * 1024.0))
}

pub fn print_memory(label: &str) {
    match resident_mb() {
        Some(mb) => println!("memory {label}: {mb:.1} MB"),
        None => println!("memory {label}: unavailable"),
    }
}

/// Runs every case (`kind<TAB>input<TAB>accepted|accepted`) and prints the
/// report. `convert` returns candidates best first.
pub fn run(cases: &str, convert: impl Fn(&str) -> Vec<String>) {
    let mut keystrokes: Vec<(Duration, String)> = Vec::new();
    let mut totals: Vec<(String, [usize; 3])> = Vec::new();
    for line in cases
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut fields = line.split('\t');
        let (Some(kind), Some(input), Some(accepted), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            panic!("bad case line: {line}");
        };
        // The panel refreshes on every keystroke, so time each prefix.
        for end in 1..=input.len() {
            let prefix = &input[..end];
            let start = Instant::now();
            for _ in 0..ROUNDS {
                std::hint::black_box(convert(std::hint::black_box(prefix)));
            }
            keystrokes.push((start.elapsed() / ROUNDS as u32, prefix.to_owned()));
        }
        let candidates = convert(input);
        let rank = candidates
            .iter()
            .take(PAGE)
            .position(|c| accepted.split('|').any(|a| a == c));
        let index = totals
            .iter()
            .position(|(k, _)| k == kind)
            .unwrap_or_else(|| {
                totals.push((kind.to_owned(), [0; 3]));
                totals.len() - 1
            });
        let counts = &mut totals[index].1;
        counts[0] += 1;
        counts[1] += usize::from(rank == Some(0));
        counts[2] += usize::from(rank.is_some());
        let mark = match rank {
            Some(0) => "ok  ".to_owned(),
            Some(r) => format!("#{}  ", r + 1),
            None => "MISS".to_owned(),
        };
        println!(
            "{mark} {input} -> {}",
            candidates.first().map_or("(none)", |c| c)
        );
        if rank != Some(0) {
            println!("       want {accepted}; got {candidates:?}");
        }
    }
    println!();
    for (kind, [count, first, page]) in &totals {
        println!("{kind}: first {first}/{count}, within {PAGE} {page}/{count}");
    }
    keystrokes.sort();
    let at = |percent: usize| keystrokes[(keystrokes.len() - 1) * percent / 100].0;
    println!(
        "keystroke latency: median {:?}, p95 {:?}, max {:?} ({} letters)",
        at(50),
        at(95),
        at(100),
        keystrokes.last().map_or(0, |k| k.1.len())
    );
}
