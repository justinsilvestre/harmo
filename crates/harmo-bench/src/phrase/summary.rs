//! Sums the phrase figures of pieces by corpus, for the corpora whose labels mark phrase endings.

use crate::phrase::matching::{PHRASE_ROWS, PhraseCounts};
use crate::runner::PieceResult;
use harmo::readers::phrase::Evidence;

/// The corpora summarized, by name, and how a piece is recognized as one of them.
pub const PHRASE_GROUPS: &[(&str, &str)] =
    &[("MPS", "-mps"), ("BPS", "-bps"), ("Bach chorales", "early_choral"), ("TAVERN", "-tavern")];

/// The summed phrase figures of the pieces of one corpus that have labeled phrase endings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhraseGroup {
    pub name: String,
    pub pieces: u64,
    pub bars: u64,
    pub now: [PhraseCounts; PHRASE_ROWS],
    pub top: [PhraseCounts; PHRASE_ROWS],
}

/// Returns the name of each row of the measure.
pub fn row_names() -> [&'static str; PHRASE_ROWS] {
    let mut names = ["cadence arrivals"; PHRASE_ROWS];
    for (row, (name, _)) in Evidence::ADDED.iter().enumerate() {
        names[row + 1] = name;
    }
    names
}

/// Sums the results by corpus.
pub fn summarize_phrases(results: &[PieceResult]) -> Vec<PhraseGroup> {
    PHRASE_GROUPS.iter().map(|&(name, set)| group(results, name, set)).collect()
}

fn group(results: &[PieceResult], name: &str, set: &str) -> PhraseGroup {
    let mut group = PhraseGroup { name: name.to_string(), ..PhraseGroup::default() };
    let is_member = |result: &&PieceResult| result.sets.iter().any(|s| s.ends_with(set));
    for phrases in results.iter().filter(is_member).filter_map(|r| r.phrases.as_ref()) {
        group.pieces += 1;
        group.bars += phrases.bars;
        for row in 0..PHRASE_ROWS {
            group.now[row].merge(&phrases.now[row]);
            group.top[row].merge(&phrases.top[row]);
        }
    }
    group
}

/// Prints each corpus's precision and recall for each row, at the time and at the end.
pub fn print_phrases(groups: &[PhraseGroup]) {
    println!(
        "\nphrase endings (at the time | at the end; detected/matched precision recall), tolerance {} quarter notes",
        crate::cadence::matching::CADENCE_TOLERANCE
    );
    for group in groups {
        let labels = group.now[0].labels;
        println!("{} ({} pieces, {} bars, {labels} labels)", group.name, group.pieces, group.bars);
        for (row, name) in row_names().iter().enumerate() {
            println!("  {name:<22} {} | {}", describe(&group.now[row]), describe(&group.top[row]));
        }
    }
}

fn describe(counts: &PhraseCounts) -> String {
    let percent = |a: u64, b: u64| if b == 0 { f64::NAN } else { 100.0 * a as f64 / b as f64 };
    format!(
        "{}/{} P{:.0} R{:.0}",
        counts.detections,
        counts.matched,
        percent(counts.matched, counts.detections),
        percent(counts.matched, counts.labels)
    )
}
