//! Prints how the key changes offered compare with the experts', by split and collection, with 95% intervals from
//! resampling the pieces, and their change from a previous run.

use super::KeyChangeCounts;
use crate::bootstrap::{RESAMPLES, bootstrap_statistic};
use crate::closure::intervals::{SPLITS, format_change, format_rate};
use crate::judging_point::JudgingPoint;
use crate::report::RunRecord;
use crate::runner::PieceResult;
use std::collections::{BTreeSet, HashMap};

const SEED: u64 = 13;
/// The fewest pieces of a collection reported on its own.
pub const FEWEST_PIECES: usize = 10;

const NAMES: [&str; 6] = [
    "labels offered",
    "  by chance",
    "  beyond chance",
    "no expert",
    "  tonicized there",
    "range in quarters",
];

/// The figures from summed counts: the share of labels offered, that by chance and the difference, the share of what is offered
/// that no expert accounts for and that an expert hears as a tonicization, in percent, and the mean range.
fn figures(sums: &[f64]) -> Vec<f64> {
    let [labels, met, chance, offered, matched, tonicized, range] = sums else { unreachable!() };
    let share = |part: f64, whole: f64| if whole == 0.0 { f64::NAN } else { 100.0 * part / whole };
    vec![
        share(*met, *labels),
        share(*chance, *labels),
        share(met - chance, *labels),
        share(offered - matched - tonicized, *offered),
        share(*tonicized, *offered),
        share(*range, *offered) / 100.0,
    ]
}

fn flat(counts: &KeyChangeCounts) -> Vec<f64> {
    let KeyChangeCounts { labels, labels_offered, by_chance, offered, matched, tonicized, range } = *counts;
    let [labels, met, offered, matched, tonicized] =
        [labels, labels_offered, offered, matched, tonicized].map(|count| count as f64);
    vec![labels, met, by_chance, offered, matched, tonicized, range]
}

fn counts_of(result: &PieceResult, point: JudgingPoint) -> Option<&KeyChangeCounts> {
    result.judged.at(point).key_changes.as_ref()
}

/// The pieces of each split, and of each of its collections that has enough of them.
fn groups(results: &[PieceResult], point: JudgingPoint) -> Vec<(String, Vec<&PieceResult>)> {
    let mut groups = Vec::new();
    for (split, set) in SPLITS {
        let in_split: Vec<&PieceResult> = results
            .iter()
            .filter(|r| r.sets.iter().any(|s| s == set) && counts_of(r, point).is_some())
            .collect();
        let prefix = format!("{set}-");
        let collections: BTreeSet<&String> =
            in_split.iter().flat_map(|r| &r.sets).filter(|s| s.starts_with(&prefix)).collect();
        let collection = |name: &String| {
            (name.clone(), in_split.iter().copied().filter(|r| r.sets.contains(name)).collect::<Vec<_>>())
        };
        groups.push((split.to_string(), in_split.clone()));
        groups.extend(collections.into_iter().map(collection).filter(|(_, r)| r.len() >= FEWEST_PIECES));
    }
    groups.retain(|(_, pieces)| !pieces.is_empty());
    groups
}

/// Prints the figures of each group, with their changes from the previous run where it holds them.
pub fn print_key_changes(
    results: &[PieceResult],
    previous: Option<&RunRecord>,
    (point, when): (JudgingPoint, &str),
) {
    println!("\nkey changes offered, judged {when}; 95% intervals from resampling pieces");
    println!(
        "  labels: the main expert's changes of key; offered: between the same keys, the new one beginning within the range \
         offered, a quarter note either way"
    );
    let old: HashMap<&str, &KeyChangeCounts> = previous.map_or_else(HashMap::new, |previous| {
        let counts = previous.pieces.iter().map(|p| (p.id.as_str(), p.judged.at(point)));
        counts.filter_map(|(id, judged)| Some((id, judged.as_ref()?.key_changes.as_ref()?))).collect()
    });
    for (name, pieces) in groups(results, point) {
        let counts: Vec<Vec<f64>> = pieces.iter().map(|r| flat(counts_of(r, point).unwrap())).collect();
        let total = |index: usize| counts.iter().map(|c| c[index]).sum::<f64>();
        println!("{name} ({} pieces): {} labels, {} offered", pieces.len(), total(0), total(3));
        let paired: Vec<Vec<f64>> = pieces
            .iter()
            .filter_map(|r| {
                let now = flat(counts_of(r, point).unwrap());
                Some(now.into_iter().chain(flat(old.get(r.id.as_str())?)).collect())
            })
            .collect();
        let changes = |sums: &[f64]| {
            let (now, before) = sums.split_at(sums.len() / 2);
            figures(now).into_iter().zip(figures(before)).map(|(a, b)| a - b).collect()
        };
        let changes = (!paired.is_empty()).then(|| bootstrap_statistic(&paired, (RESAMPLES, SEED), changes));
        for (index, rate) in bootstrap_statistic(&counts, (RESAMPLES, SEED), figures).iter().enumerate() {
            let change =
                changes.as_ref().map_or(String::new(), |c| format!("  change {}", format_change(&c[index])));
            println!("  {:<18} {}{change}", NAMES[index], format_rate(rate));
        }
    }
}
