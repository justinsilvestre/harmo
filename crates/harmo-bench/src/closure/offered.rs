//! The cadences and phrase endings that the readings offered at each moment hear, as they stand at one judging
//! point, by split and
//! corpus: how many labels are offered, how much of what is offered matches no label, and how often a cadence that
//! matches no label is listed ahead of one that does, with 95% intervals from resampling the pieces, and their
//! change from a previous run.

use crate::bootstrap::{Interval, RESAMPLES, bootstrap_statistic};
use crate::cadence::labels::CadenceSource;
use crate::cadence::offered::{OfferedClosure, OfferedMatches};
use crate::cadence::summary::CADENCE_GROUPS;
use crate::closure::intervals::{SPLITS, format_change, format_rate};
use crate::judging_point::JudgingPoint;
use crate::report::RunRecord;
use crate::runner::PieceResult;
use harmo::readers::cadence::CadenceKind;
use std::collections::HashMap;

const SEED: u64 = 11;

/// The cadence types reported on DCML's labels. DCML's one plagal cadence is left out.
const TYPES: [CadenceKind; 5] =
    [CadenceKind::Pac, CadenceKind::Iac, CadenceKind::Half, CadenceKind::Deceptive, CadenceKind::Evaded];

/// One figure of the offered cadences and phrase endings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfferedFigure {
    /// Offered cadences of one type against labels of that type.
    Type(CadenceKind),
    /// Offered cadences against labels, whatever their types; against phrase endings where those are the labels.
    AnyType,
    /// Offered phrase endings against labeled ones.
    Phrases,
}

impl OfferedFigure {
    pub fn name(self) -> String {
        match self {
            OfferedFigure::Type(kind) => format!("{} cadences", kind.abbreviation()),
            OfferedFigure::AnyType => "cadences of any type".into(),
            OfferedFigure::Phrases => "phrase endings".into(),
        }
    }

    fn matches(self, closure: &OfferedClosure) -> OfferedMatches {
        match self {
            OfferedFigure::Type(kind) => closure.by_type[kind as usize],
            OfferedFigure::AnyType => closure.any,
            OfferedFigure::Phrases => closure.phrases.unwrap_or_default(),
        }
    }
}

/// The counts of a piece behind every figure, one after the other: for each figure its labels, labels offered,
/// offered and unexplained; then the moments judged for order and those out of order.
fn flat_counts(closure: &OfferedClosure, figures: &[OfferedFigure]) -> Vec<f64> {
    let mut counts: Vec<f64> = Vec::new();
    for figure in figures {
        let m = figure.matches(closure);
        counts.extend([m.labels, m.labels_offered, m.offered, m.unexplained].map(|n| n as f64));
    }
    counts.extend([closure.order.moments as f64, closure.order.out_of_order as f64]);
    counts
}

/// From summed flat counts: for each figure the share of labels offered and the share of what is offered that is
/// unexplained, then the share of moments out of order, in percent.
fn rates(sums: &[f64]) -> Vec<f64> {
    let share = |part: f64, whole: f64| if whole == 0.0 { f64::NAN } else { 100.0 * part / whole };
    let (figures, order) = sums.split_at(sums.len() - 2);
    let mut rates: Vec<f64> =
        figures.chunks(4).flat_map(|c| [share(c[1], c[0]), share(c[3], c[2])]).collect();
    rates.push(share(order[1], order[0]));
    rates
}

/// The offered figures of the pieces of one corpus in one split.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedTable {
    pub split: &'static str,
    pub corpus: &'static str,
    pub pieces: usize,
    pub figures: Vec<OfferedFigure>,
    /// The summed counts, as `flat_counts` orders them.
    pub totals: Vec<f64>,
    /// The rates, as `rates` orders them, with their intervals.
    pub rates: Vec<Interval>,
}

/// Returns a table for each split and labeled corpus whose pieces among the results have the offered counts.
pub fn offered_tables(results: &[PieceResult], point: JudgingPoint) -> Vec<OfferedTable> {
    let mut tables = Vec::new();
    for (split, set) in SPLITS {
        for &(corpus, source, suffix) in CADENCE_GROUPS {
            let Some(source) = source else { continue };
            let pieces = members((results, point), set, (source, suffix));
            if !pieces.is_empty() {
                tables.push(table((split, corpus, source), &pieces, point));
            }
        }
    }
    tables
}

fn offered_of(result: &PieceResult, point: JudgingPoint) -> Option<&OfferedClosure> {
    result.judged.at(point).closure.as_ref()
}

fn members<'a>(
    (results, point): (&'a [PieceResult], JudgingPoint),
    set: &str,
    (source, suffix): (CadenceSource, &str),
) -> Vec<&'a PieceResult> {
    let is_member = |r: &&PieceResult| {
        r.sets.iter().any(|s| s == set)
            && r.sets.iter().any(|s| s.ends_with(suffix))
            && r.cadences.as_ref().is_some_and(|c| c.source == Some(source))
            && offered_of(r, point).is_some()
    };
    results.iter().filter(is_member).collect()
}

fn figures(source: CadenceSource, pieces: &[&PieceResult], point: JudgingPoint) -> Vec<OfferedFigure> {
    let mut figures: Vec<OfferedFigure> = match source {
        CadenceSource::Dcml => TYPES.iter().map(|&k| OfferedFigure::Type(k)).collect(),
        CadenceSource::PhraseEnds => vec![],
    };
    figures.push(OfferedFigure::AnyType);
    if pieces.iter().any(|r| offered_of(r, point).is_some_and(|o| o.phrases.is_some())) {
        figures.push(OfferedFigure::Phrases);
    }
    figures
}

fn table(
    (split, corpus, source): (&'static str, &'static str, CadenceSource),
    pieces: &[&PieceResult],
    point: JudgingPoint,
) -> OfferedTable {
    let figures = figures(source, pieces, point);
    let counts: Vec<Vec<f64>> =
        pieces.iter().map(|r| flat_counts(offered_of(r, point).unwrap(), &figures)).collect();
    let rates = bootstrap_statistic(&counts, (RESAMPLES, SEED), rates);
    let mut totals = vec![0.0; counts[0].len()];
    counts.iter().for_each(|c| totals.iter_mut().zip(c).for_each(|(t, v)| *t += v));
    OfferedTable { split, corpus, pieces: pieces.len(), figures, totals, rates }
}

/// Prints every table: for each figure the labels, the share offered, what is offered and the share of it
/// unexplained; then the order. `when` says when the readings offered are judged.
pub fn print_offered(tables: &[OfferedTable], when: &str) {
    println!("\ncadences and phrase endings offered, judged {when}; 95% intervals from resampling pieces");
    println!(
        "  labels offered: labels that a reading offered hears within a quarter note; unexplained: what is offered that no label accounts for"
    );
    for table in tables {
        println!("{} {} ({} pieces)", table.split, table.corpus, table.pieces);
        for (i, figure) in table.figures.iter().enumerate() {
            let t = &table.totals[4 * i..4 * i + 4];
            if t[0] == 0.0 {
                continue;
            }
            println!(
                "  {:<22} labels {:>5}  offered {}  found {:>5}  unexplained {}",
                figure.name(),
                t[0],
                format_rate(&table.rates[2 * i]),
                t[2],
                format_rate(&table.rates[2 * i + 1]),
            );
        }
        let order = &table.totals[table.totals.len() - 2..];
        if order[0] > 0.0 && has_types(table) {
            println!(
                "  {:<22} {} of {} moments with a labeled cadence offered list an unexplained cadence ahead of it",
                "order",
                format_rate(table.rates.last().unwrap()),
                order[0]
            );
        }
    }
}

/// Prints, for each table, the change in each offered rate from the previous run, with 95% intervals from
/// resampling the pieces present in both, paired by id.
pub fn print_offered_changes(
    results: &[PieceResult],
    previous: &RunRecord,
    (point, when): (JudgingPoint, &str),
) {
    let old: HashMap<&str, &OfferedClosure> = previous
        .pieces
        .iter()
        .filter_map(|p| Some((p.id.as_str(), p.judged.at(point).as_ref()?.closure.as_ref()?)))
        .collect();
    if old.is_empty() {
        println!("\ncadences and phrase endings offered, judged {when}: the previous run does not hold them");
        return;
    }
    println!("\ncadences and phrase endings offered, judged {when}: change in points, 95% vs previous");
    for table in offered_tables(results, point) {
        let paired: Vec<&PieceResult> = results
            .iter()
            .filter(|r| old.contains_key(r.id.as_str()) && in_table((r, point), &table))
            .collect();
        if paired.is_empty() {
            continue;
        }
        let counts: Vec<Vec<f64>> = paired
            .iter()
            .map(|r| {
                let now = flat_counts(offered_of(r, point).unwrap(), &table.figures);
                now.into_iter().chain(flat_counts(old[r.id.as_str()], &table.figures)).collect()
            })
            .collect();
        let changes = bootstrap_statistic(&counts, (RESAMPLES, SEED), rate_changes);
        for (i, figure) in table.figures.iter().enumerate() {
            println!(
                "  {} {:<14} {:<22} offered {}  unexplained {}",
                table.split,
                table.corpus,
                figure.name(),
                format_change(&changes[2 * i]),
                format_change(&changes[2 * i + 1]),
            );
        }
        println!(
            "  {} {:<14} {:<22} {}",
            table.split,
            table.corpus,
            "order",
            format_change(changes.last().unwrap())
        );
    }
}

/// Reports whether the table's labels name cadence types. Where they do not, any cadence offered near a label
/// matches it, so no cadence can be listed out of order.
fn has_types(table: &OfferedTable) -> bool {
    table.figures.iter().any(|figure| matches!(figure, OfferedFigure::Type(_)))
}

fn in_table((result, point): (&PieceResult, JudgingPoint), table: &OfferedTable) -> bool {
    let set = SPLITS.iter().find(|(name, _)| *name == table.split).map_or("", |(_, set)| *set);
    let group = CADENCE_GROUPS.iter().find(|(name, _, _)| *name == table.corpus);
    let Some(&(_, Some(source), suffix)) = group else { return false };
    !members((std::slice::from_ref(result), point), set, (source, suffix)).is_empty()
}

/// The change in each rate, from summed counts: the current run's, then the previous run's.
fn rate_changes(sums: &[f64]) -> Vec<f64> {
    let (now, before) = sums.split_at(sums.len() / 2);
    rates(now).into_iter().zip(rates(before)).map(|(a, b)| a - b).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_give_the_share_offered_and_the_share_unexplained_of_each_figure_then_the_order() {
        let rates = rates(&[10.0, 5.0, 20.0, 5.0, 4.0, 1.0]);
        assert_eq!(rates, vec![50.0, 25.0, 25.0]);
    }
}
