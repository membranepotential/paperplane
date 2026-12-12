//! The flights of the held-out planes: every entry of `expectations.rs`,
//! decided by the flying program, one row per entry. Print the table with
//!
//! ```sh
//! cargo test -p paper-flight --test generalisation -- --nocapture held_out
//! ```

use crate::expectation::{Expectation, Source, Subject};
use crate::expectations::EXPECTATIONS;
use crate::flight::{Asked, Decision, Fleet, claim_words};

fn name(subject: Subject) -> &'static str {
    match subject {
        Subject::Corpus(plane) => plane.file(),
        Subject::Preset(preset) => preset.id(),
    }
}

/// One row of the table: number, plane, firmness code, trim, claim, what
/// the model gave or why not, verdict.
fn row(number: usize, entry: &Expectation, trim: &str, decision: &Decision) -> String {
    format!(
        "| {number} | `{}` | {} | {trim} | {} | {} | {:?} |",
        name(entry.about),
        entry.source.code(),
        claim_words(&entry.claim),
        decision.words(),
        decision.verdict(),
    )
}

/// Every entry of the corpus, flown and decided.
pub fn flights() -> Vec<(String, Decision)> {
    let asked: Vec<Asked> =
        EXPECTATIONS.iter().map(|entry| Asked { about: entry.about, trim: entry.trim, claim: entry.claim }).collect();
    let fleet = Fleet::for_statements(&asked);
    let decisions = fleet.decide_all(&asked);
    EXPECTATIONS
        .iter()
        .zip(decisions)
        .enumerate()
        .map(|(index, (entry, decision))| {
            let trim = fleet.get(entry.about, entry.trim).trim_words();
            (row(index + 1, entry, &trim, &decision), decision)
        })
        .collect()
}

#[test]
fn every_entry_of_the_corpus_is_flown_and_decided() {
    let flown = flights();
    println!("| # | Plane | Code | Trim | The claim | The model gave | Verdict |");
    println!("|---|---|---|---|---|---|---|");
    for (row, _) in &flown {
        println!("{row}");
    }
    assert_eq!(flown.len(), EXPECTATIONS.len());
    let physics = EXPECTATIONS.iter().filter(|entry| matches!(entry.source, Source::Physics { .. })).count();
    println!("\n{} entries, {physics} of them from physics", flown.len());
}
