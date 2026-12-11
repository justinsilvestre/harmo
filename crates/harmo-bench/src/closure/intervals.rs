//! Precision, recall and F1 of the detected cadences and of the placed phrase endings, by split and corpus,
//! with 95% intervals from resampling the pieces, and their change from a previous run.

use crate::bootstrap::{Interval, RESAMPLES, bootstrap_statistic};
use crate::cadence::labels::CadenceSource;
use crate::cadence::matching::CADENCE_TOLERANCE;
use crate::cadence::summary::CADENCE_GROUPS;
use crate::closure::counts::{Matches, PieceClosure, rates};
use crate::report::RunRecord;
use crate::runner::PieceResult;
use harmo::readers::cadence::CadenceKind;
use std::collections::HashMap;

const SEED: u64 = 9;

/// The splits reported, by name and by the set that marks a piece as one of them.
pub const SPLITS: [(&str, &str); 2] = [("tune", "tune"), ("test", "anet-test")];

/// The cadence types reported on DCML's labels. DCML's one plagal cadence is left out.
const TYPES: [CadenceKind; 5] =
    [CadenceKind::Pac, CadenceKind::Iac, CadenceKind::Half, CadenceKind::Deceptive, CadenceKind::Evaded];

/// Which reading of the engine a figure reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    /// The reading ranked first at the end, traced back from the end of the piece.
    Top,
    /// The readings held at each moment.
    Now,
}

/// One figure of the measure, which reads one kind of count from each piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Figure {
    /// Detected cadences of one type against labels of that type.
    Type(CadenceKind),
    /// Detected cadences against labels, whatever their types; against phrase endings where those are the labels.
    AnyType,
    /// The phrase endings that the reader places.
    Phrases,
    /// The phrase endings that the reader places without weighing fermatas.
    PhrasesWithoutFermatas,
    /// The reader's phrase endings against the second analyst's.
    SecondAnalyst,
    /// The second analyst's phrase endings against the first's, which no reading of the engine affects.
    Analysts,
}

impl Figure {
    pub fn name(self) -> String {
        match self {
            Figure::Type(kind) => format!("{} cadences", kind.abbreviation()),
            Figure::AnyType => "cadences of any type".into(),
            Figure::Phrases => "phrase endings".into(),
            Figure::PhrasesWithoutFermatas => "phrase endings, reader without fermatas".into(),
            Figure::SecondAnalyst => "phrase endings against the second expert".into(),
            Figure::Analysts => "second expert against the first".into(),
        }
    }

    fn counts(self, piece: &PieceClosure, reading: Reading) -> Option<Matches> {
        let cadences = if reading == Reading::Top { &piece.cadences_top } else { &piece.cadences_now };
        let phrases = if reading == Reading::Top { piece.phrases_top } else { piece.phrases_now };
        let second = piece.second.map(|s| if reading == Reading::Top { s.top } else { s.now });
        match self {
            Figure::Type(kind) => Some(cadences.by_type[kind as usize]),
            Figure::AnyType => Some(cadences.any),
            Figure::Phrases => phrases.map(|p| p.reader),
            Figure::PhrasesWithoutFermatas => phrases.map(|p| p.without_fermatas),
            Figure::SecondAnalyst => second,
            Figure::Analysts => piece.second.map(|s| s.analysts),
        }
    }
}

/// A figure in one reading, with its summed counts and its precision, recall and F1 with 95% intervals.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub figure: Figure,
    pub reading: Reading,
    pub totals: Matches,
    pub rates: Vec<Interval>,
}

/// The figures of the pieces of one corpus in one split.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosureTable {
    pub split: &'static str,
    pub corpus: &'static str,
    pub pieces: usize,
    pub rows: Vec<Row>,
}

/// Returns a table for each split and labeled corpus that has pieces among the results.
pub fn closure_tables(results: &[PieceResult]) -> Vec<ClosureTable> {
    let mut tables = Vec::new();
    for (split, set) in SPLITS {
        for &(corpus, source, suffix) in CADENCE_GROUPS {
            let Some(source) = source else { continue };
            let pieces = members(results, set, (source, suffix));
            if !pieces.is_empty() {
                tables.push(table(split, corpus, source, &pieces));
            }
        }
    }
    tables
}

/// The closure counts of the results in the split marked by `set` and in the corpus, with the corpus's source.
fn members<'a>(
    results: &'a [PieceResult],
    set: &str,
    (source, suffix): (CadenceSource, &str),
) -> Vec<&'a PieceResult> {
    let is_member = |r: &&PieceResult| {
        r.sets.iter().any(|s| s == set)
            && r.sets.iter().any(|s| s.ends_with(suffix))
            && r.cadences.as_ref().is_some_and(|c| c.source == Some(source))
            && r.closure.is_some()
    };
    results.iter().filter(is_member).collect()
}

/// The figures and readings reported for a corpus with the given source.
fn figures(corpus: &str, source: CadenceSource, pieces: &[&PieceResult]) -> Vec<(Figure, Reading)> {
    let mut figures: Vec<Figure> = match source {
        CadenceSource::Dcml => TYPES.iter().map(|&k| Figure::Type(k)).collect(),
        CadenceSource::PhraseEnds => vec![],
    };
    figures.extend([Figure::AnyType, Figure::Phrases]);
    if corpus == "Bach chorales" {
        figures.push(Figure::PhrasesWithoutFermatas);
    }
    let has_second = pieces.iter().any(|r| r.closure.is_some_and(|c| c.second.is_some()));
    if has_second {
        figures.push(Figure::SecondAnalyst);
    }
    let mut rows: Vec<(Figure, Reading)> =
        figures.iter().flat_map(|&f| [(f, Reading::Top), (f, Reading::Now)]).collect();
    if has_second {
        rows.push((Figure::Analysts, Reading::Top));
    }
    rows
}

fn table(
    split: &'static str,
    corpus: &'static str,
    source: CadenceSource,
    pieces: &[&PieceResult],
) -> ClosureTable {
    let rows = figures(corpus, source, pieces);
    let counts: Vec<Vec<f64>> =
        pieces.iter().map(|r| flat_counts(r.closure.as_ref().unwrap(), &rows)).collect();
    let intervals = bootstrap_statistic(&counts, (RESAMPLES, SEED), all_rates);
    let mut totals = vec![0.0; counts[0].len()];
    counts.iter().for_each(|c| totals.iter_mut().zip(c).for_each(|(t, v)| *t += v));
    let rows = rows
        .iter()
        .enumerate()
        .map(|(i, &(figure, reading))| Row {
            figure,
            reading,
            totals: Matches {
                labels: totals[3 * i] as u64,
                detections: totals[3 * i + 1] as u64,
                matched: totals[3 * i + 2] as u64,
            },
            rates: intervals[3 * i..3 * i + 3].to_vec(),
        })
        .filter(|row| row.totals.labels > 0)
        .collect();
    ClosureTable { split, corpus, pieces: pieces.len(), rows }
}

/// Labels, detections and matches of each row, one after the other, zero where the piece lacks the figure.
fn flat_counts(piece: &PieceClosure, rows: &[(Figure, Reading)]) -> Vec<f64> {
    let counts = |&(figure, reading): &(Figure, Reading)| {
        let m = figure.counts(piece, reading).unwrap_or_default();
        [m.labels as f64, m.detections as f64, m.matched as f64]
    };
    rows.iter().flat_map(counts).collect()
}

/// Precision, recall and F1 of each row, from summed flat counts.
fn all_rates(sums: &[f64]) -> Vec<f64> {
    sums.chunks(3).flat_map(|c| rates(c[0], c[1], c[2])).collect()
}

/// Prints every table, with precision, recall and F1 and their intervals.
pub fn print_closure(tables: &[ClosureTable]) {
    println!(
        "\ncadences and phrase endings, 95% intervals from resampling pieces; a match is within {CADENCE_TOLERANCE} quarter note"
    );
    for table in tables {
        println!("{} {} ({} pieces)", table.split, table.corpus, table.pieces);
        for row in &table.rows {
            println!(
                "  {:<3} {:<38} labels {:>5} found {:>5}  P {}  R {}  F1 {}",
                reading_name(row.reading),
                row.figure.name(),
                row.totals.labels,
                row.totals.detections,
                format_rate(&row.rates[0]),
                format_rate(&row.rates[1]),
                format_rate(&row.rates[2]),
            );
        }
    }
}

pub fn reading_name(reading: Reading) -> &'static str {
    match reading {
        Reading::Top => "top",
        Reading::Now => "now",
    }
}

pub fn format_rate(interval: &Interval) -> String {
    if interval.change.is_nan() {
        return format!("{:>18}", "-");
    }
    format!("{:>5.1} [{:>4.1},{:>5.1}]", interval.change, interval.low, interval.high)
}

/// Prints, for each table, the change in precision, recall and F1 of each row from the previous run, with
/// 95% intervals from resampling the pieces present in both, paired by id.
pub fn print_closure_changes(results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, &PieceClosure> =
        previous.pieces.iter().filter_map(|p| Some((p.id.as_str(), p.closure.as_ref()?))).collect();
    if old.is_empty() {
        println!("cadences and phrase endings, 95% vs previous: the previous run lacks the counts per piece");
        return;
    }
    println!("\ncadences and phrase endings, change in F1, precision and recall, 95% vs previous");
    for table in closure_tables(results) {
        let paired: Vec<&PieceResult> =
            results.iter().filter(|r| old.contains_key(r.id.as_str()) && in_table(r, &table)).collect();
        if paired.is_empty() {
            continue;
        }
        let rows: Vec<(Figure, Reading)> = table.rows.iter().map(|r| (r.figure, r.reading)).collect();
        let counts: Vec<Vec<f64>> = paired
            .iter()
            .map(|r| {
                let now = flat_counts(r.closure.as_ref().unwrap(), &rows);
                now.into_iter().chain(flat_counts(old[r.id.as_str()], &rows)).collect()
            })
            .collect();
        let changes = bootstrap_statistic(&counts, (RESAMPLES, SEED), rate_changes);
        for (i, (figure, reading)) in rows.iter().enumerate() {
            println!(
                "  {} {:<14} {:<3} {:<38} F1 {}  P {}  R {}",
                table.split,
                table.corpus,
                reading_name(*reading),
                figure.name(),
                format_change(&changes[3 * i + 2]),
                format_change(&changes[3 * i]),
                format_change(&changes[3 * i + 1]),
            );
        }
    }
}

fn in_table(result: &PieceResult, table: &ClosureTable) -> bool {
    let set = SPLITS.iter().find(|(name, _)| *name == table.split).map_or("", |(_, set)| *set);
    let group = CADENCE_GROUPS.iter().find(|(name, _, _)| *name == table.corpus);
    let Some(&(_, Some(source), suffix)) = group else { return false };
    !members(std::slice::from_ref(result), set, (source, suffix)).is_empty()
}

/// The change in each rate of each row, from summed counts: the current run's rows, then the previous run's.
fn rate_changes(sums: &[f64]) -> Vec<f64> {
    let (now, before) = sums.split_at(sums.len() / 2);
    all_rates(now).into_iter().zip(all_rates(before)).map(|(a, b)| a - b).collect()
}

pub fn format_change(interval: &Interval) -> String {
    if interval.change.is_nan() {
        return format!("{:>25}", "-");
    }
    format!("{:>+7.3} [{:>+7.3},{:>+7.3}]", interval.change, interval.low, interval.high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_changes_compare_the_current_counts_with_the_previous() {
        let changes = rate_changes(&[10.0, 10.0, 8.0, 10.0, 10.0, 5.0]);
        assert!((changes[2] - 30.0).abs() < 1e-9);
    }

    #[test]
    fn rates_are_read_three_counts_at_a_time() {
        assert_eq!(all_rates(&[4.0, 2.0, 1.0, 1.0, 1.0, 1.0]).len(), 6);
    }
}
