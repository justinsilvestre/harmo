//! Saves the alternatives of each piece by kind of difference, and compares a run with a saved one,
//! with 95% intervals from resampling the pieces.

use super::alternative_kinds::{AlternativeTally, KindCounts};
use super::report_text::alternatives::table_rows;
use super::report_text::is_subset;
use super::summary::{PieceDifferences, SetDifferences};
use crate::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use crate::judging_point::JudgingPoint;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where the last run of `differences` saves its alternatives.
pub const LATEST: &str = "runs/differences-latest.json";

#[derive(Serialize, Deserialize)]
pub struct AlternativesRun {
    /// The point at which the readings offered were judged. Runs saved before the end of the piece was one lack it.
    #[serde(default = "two_bars")]
    pub judged_at: JudgingPoint,
    pub pieces: Vec<PieceAlternatives>,
}

fn two_bars() -> JudgingPoint {
    JudgingPoint::TwoBars
}

#[derive(Serialize, Deserialize)]
pub struct PieceAlternatives {
    pub id: String,
    pub alternatives: AlternativeTally,
}

/// Saves the alternatives of each piece to `runs/differences-TIMESTAMP.json` and to `LATEST`, and returns the first.
pub fn save(differences: &[PieceDifferences], timestamp: u64) -> Result<PathBuf, String> {
    let piece =
        |d: &PieceDifferences| PieceAlternatives { id: d.id.clone(), alternatives: d.alternatives.clone() };
    let judged_at = differences.first().map_or(JudgingPoint::End, |d| d.judged_at);
    let run = AlternativesRun { judged_at, pieces: differences.iter().map(piece).collect() };
    let json = serde_json::to_string(&run).map_err(|e| e.to_string())?;
    let path = PathBuf::from(format!("runs/differences-{timestamp}.json"));
    std::fs::create_dir_all("runs").map_err(|e| e.to_string())?;
    for target in [path.as_path(), Path::new(LATEST)] {
        std::fs::write(target, &json).map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(path)
}

pub fn load(path: &Path) -> Result<AlternativesRun, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Prints, for each set that is not a subset of another, the change from `previous` by kind, over the pieces in
/// both runs: in unexplained and acceptable alternatives per moment, in acceptable less twice unexplained (the
/// two-to-one rule), and in the share of moments misordered, in points, each with its 95% interval. Says why not where
/// the two runs judge the readings offered at different points.
pub fn print_comparison(
    sets: &[SetDifferences],
    differences: &[PieceDifferences],
    previous: &AlternativesRun,
) {
    if let Some(now) = sets.iter().map(|set| set.judged_at).find(|&point| point != previous.judged_at) {
        let option = if now == JudgingPoint::End { "add --two-bars" } else { "leave out --two-bars" };
        println!(
            "\nno comparison: the previous run judges the readings offered at another point of the piece \
             (docs/measures.md, \"Two judging points\"). To compare with it, {option}."
        );
        return;
    }
    let old: HashMap<&str, &AlternativeTally> =
        previous.pieces.iter().map(|p| (p.id.as_str(), &p.alternatives)).collect();
    for set in sets.iter().filter(|s| !is_subset(&s.name, sets)) {
        let pairs: Vec<Pair> = differences
            .iter()
            .filter(|d| d.sets.contains(&set.name))
            .filter_map(|d| Some((&d.alternatives, *old.get(d.id.as_str())?)))
            .filter(|(now, before)| now.frames > 0 && before.frames > 0)
            .collect();
        if !pairs.is_empty() {
            print_set(&set.name, &pairs);
        }
    }
}

/// A piece's alternatives in this run and in the previous one.
type Pair<'a> = (&'a AlternativeTally, &'a AlternativeTally);

fn print_set(name: &str, pairs: &[Pair]) {
    println!(
        "\n== {name}: alternatives by kind, change from the previous run, 95% ({} pieces) ==",
        pairs.len()
    );
    println!(
        "  {:<46} {:>26} {:>26} {:>26} {:>26}",
        "kind",
        "unexplained per moment",
        "acceptable per moment",
        "acceptable - 2 unexplained",
        "misordered (points)"
    );
    let named = named_kinds(pairs);
    for row in named.iter().map(|n| Some(n.as_str())).chain([Some("other"), None]) {
        let counts = |tally: &AlternativeTally| row_counts(tally, &named, row);
        let cells: Vec<String> = changes(pairs, counts).iter().map(format_interval).collect();
        println!("  {:<46} {}", row.unwrap_or("all"), cells.join(" "));
    }
}

/// The kinds given a row of their own in either run, in the order of this run's table, then those only in the
/// previous run; the rest are merged into "other".
fn named_kinds(pairs: &[Pair]) -> Vec<String> {
    let (mut now, mut before) = (AlternativeTally::default(), AlternativeTally::default());
    pairs.iter().for_each(|(n, b)| {
        now.merge(n);
        before.merge(b)
    });
    let named = |tally: &AlternativeTally| table_rows(tally).into_iter().map(|(name, _)| name);
    let mut kinds: Vec<String> = Vec::new();
    for name in named(&now).chain(named(&before)).filter(|name| name != "other") {
        if !kinds.contains(&name) {
            kinds.push(name);
        }
    }
    kinds
}

/// The counts of one row: a named kind, the kinds not named ("other"), or every kind (`None`).
fn row_counts(tally: &AlternativeTally, named: &[String], row: Option<&str>) -> KindCounts {
    let in_row = |name: &String| match row {
        None => true,
        Some("other") => !named.contains(name),
        Some(kind) => name == kind,
    };
    let mut counts = KindCounts::default();
    tally.kinds.iter().filter(|(name, _)| in_row(name)).for_each(|(_, k)| counts.merge(k));
    counts
}

fn changes(pairs: &[Pair], counts: impl Fn(&AlternativeTally) -> KindCounts) -> Vec<Interval> {
    let values = |tally: &AlternativeTally| {
        let k = counts(tally);
        [tally.frames, k.unexplained(), k.acceptable(), k.misordered].map(|n| n as f64)
    };
    let rows: Vec<Vec<f64>> =
        pairs.iter().map(|(now, before)| [values(now), values(before)].concat()).collect();
    bootstrap_statistic(&rows, (RESAMPLES, SEED), |sums| {
        let rate = |i: usize| sums[i] / sums[0] - sums[i + 4] / sums[4];
        let (unexplained, acceptable) = (rate(1), rate(2));
        vec![unexplained, acceptable, acceptable - 2.0 * unexplained, 100.0 * rate(3)]
    })
}

fn format_interval(interval: &Interval) -> String {
    let Interval { change, low, high } = interval;
    format!("{:>26}", format!("{change:+.4} [{low:+.4},{high:+.4}]"))
}
