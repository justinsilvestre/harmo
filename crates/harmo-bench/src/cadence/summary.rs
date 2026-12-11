//! Sums the cadence figures of pieces by corpus, for the corpora that carry cadence labels or phrase endings
//! and for the Well-Tempered Clavier, whose contrapuntal texture has no labels but shows how often the
//! detector names a cadence.

use crate::cadence::labels::CadenceSource;
use crate::cadence::matching::CadenceCounts;
use crate::runner::PieceResult;

/// The corpora summarized, by name: what their labels give, and how a piece is recognized as one of them.
pub const CADENCE_GROUPS: &[(&str, Option<CadenceSource>, &str)] = &[
    ("MPS", Some(CadenceSource::Dcml), "-mps"),
    ("BPS", Some(CadenceSource::Dcml), "-bps"),
    ("Bach chorales", Some(CadenceSource::PhraseEnds), "early_choral"),
    ("TAVERN", Some(CadenceSource::PhraseEnds), "-tavern"),
    ("WTC", None, "-wirwtc"),
];

/// The summed cadence figures of the pieces of one corpus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CadenceGroup {
    pub name: String,
    pub source: Option<CadenceSource>,
    pub pieces: u64,
    pub bars: u64,
    pub now: CadenceCounts,
    pub top: CadenceCounts,
}

/// Sums the results by corpus. A corpus with labels counts only its pieces that have them.
pub fn summarize_cadences(results: &[PieceResult]) -> Vec<CadenceGroup> {
    CADENCE_GROUPS.iter().map(|&(name, source, set)| group(results, name, source, set)).collect()
}

fn group(results: &[PieceResult], name: &str, source: Option<CadenceSource>, set: &str) -> CadenceGroup {
    let mut group = CadenceGroup { name: name.to_string(), source, ..CadenceGroup::default() };
    let is_member = |result: &&PieceResult| result.sets.iter().any(|s| s.ends_with(set));
    for result in results.iter().filter(is_member) {
        let Some(cadences) = &result.cadences else { continue };
        if cadences.source != source {
            continue;
        }
        group.pieces += 1;
        group.bars += cadences.bars;
        group.now.merge(&cadences.now);
        group.top.merge(&cadences.top);
    }
    group
}

/// Prints each corpus's figures for the readings ranked first at the time, then at the end, for information.
pub fn print_cadences(groups: &[CadenceGroup]) {
    println!(
        "\ncadences (at the time | at the end; labels/detected/matched by type), tolerance {} quarter notes",
        crate::cadence::matching::CADENCE_TOLERANCE
    );
    for group in groups {
        println!("{} ({} pieces, {} bars)", group.name, group.pieces, group.bars);
        for (label, counts) in [("at the time", &group.now), ("at the end", &group.top)] {
            println!("  {label}: {}", describe(counts, group.bars));
        }
    }
}

fn describe(counts: &CadenceCounts, bars: u64) -> String {
    let percent = |a: u64, b: u64| if b == 0 { f64::NAN } else { 100.0 * a as f64 / b as f64 };
    let per_100_bars = |n: u64| percent(n, bars);
    let mut text = String::new();
    for kind in harmo::readers::cadence::CadenceKind::ALL {
        let k = kind as usize;
        let (labels, detections, hits) = (counts.labels[k], counts.detections[k], counts.confusion[k][k]);
        if labels + detections > 0 {
            let (precision, recall) = (percent(hits, detections), percent(hits, labels));
            text += &format!(
                "{} {labels}/{detections}/{hits} P{precision:.0} R{recall:.0}; ",
                kind.abbreviation()
            );
        }
    }
    let matched: u64 = counts.confusion.iter().flatten().sum();
    let found: u64 = counts.phrase_ends_found.iter().sum();
    let detections: u64 = counts.detections.iter().sum();
    let labels: u64 = counts.labels.iter().sum::<u64>() + counts.phrase_ends;
    text += &format!(
        "any P{:.0} R{:.0}; key {:.0}% of {}; false per 100 bars {:.1}, labels per 100 bars {:.1}",
        percent(matched + found, detections),
        percent(matched + found, labels),
        percent(counts.key_agreements, counts.keyed_pairs),
        counts.keyed_pairs,
        per_100_bars(counts.unmatched_detections()),
        per_100_bars(labels),
    );
    text
}
