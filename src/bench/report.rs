//! Summarizes evaluation results by benchmark set, prints them, and saves them as run records.

use super::bootstrap_delay::PieceDelays;
use super::bootstrap_practical::share_intervals;
use super::bootstrap_stability::PieceStability;
use super::calibration::Calibration;
use super::closure_counts::PieceClosure;
use super::equivalence::EQUIVALENCES;
use super::interpretive_spans::InterpretiveSpans;
use super::key_status_counts::KeyStatusCounts;
use super::layer_coverage::{LAYERS, LayerCoverage, LayerSummary};
use super::layer_judged::LayerAlternatives;
use super::metrics::{Agreement, AgreementSummary};
use super::offer_delay::{DELAY_LAYERS, DelaySummary, OfferDelays};
use super::offered_counts::OfferedCounts;
use super::offered_lists::OfferedLists;
use super::practical::Kind;
use super::practical_counts::PracticalCounts;
use super::practice_explained::PracticeSummary;
use super::quantiles::{Quantiles, quantiles};
use super::runner::PieceResult;
use super::shared_reading::SharedReading;
use super::stability::Stability;
use crate::engine::search_timing::SearchTiming;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// AugmentedNet's published figures on the subsets of its test set that we can also evaluate: how often its label
/// matches the expert's exactly in key, Roman numeral, quality, inversion and root, and in all of them, the last of
/// which is the one compared.
/// Source: AugmentedNet README, table "AugmentedNet vs. other models" (Nápoles López,
/// Gotham and Fujinaga 2021), model "AugN" trained on the full dataset.
/// The TAVERN figures cover both of its analyses, while the benchmark scores only the first.
pub const AUGMENTEDNET_REFERENCE: &[(&str, [f64; 6])] = &[
    ("anet-test-wir", [0.818, 0.692, 0.859, 0.903, 0.903, 0.564]),
    ("anet-test-abc_dcml", [0.836, 0.656, 0.780, 0.769, 0.789, 0.445]),
    ("anet-test-wirwtc", [0.772, 0.697, 0.750, 0.744, 0.827, 0.462]),
    ("anet-test-haydnsun", [0.812, 0.629, 0.802, 0.827, 0.865, 0.486]),
    ("anet-test-tavern", [0.887, 0.600, 0.774, 0.788, 0.815, 0.426]),
    ("anet-test-bps", [0.850, 0.734, 0.790, 0.734, 0.844, 0.454]),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetRecord {
    pub name: String,
    pub pieces: usize,
    pub frames: u64,
    /// The figures over the frames that two experts both label, where the set has such frames.
    #[serde(default)]
    pub agreement: Option<AgreementSummary>,
    /// How soon each expert reading is offered, for each of `DELAY_LAYERS`, when it was measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_delays: Option<Vec<DelaySummary>>,
    /// The quantiles over pieces of the revision window, in quarter notes. Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_window: Option<Quantiles>,
    /// How often keys and chords change. Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stability: Option<Stability>,
    /// How often readings at each score gap match the main analyst, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<Calibration>,
    /// How many spans of the reading ranked first at the end would be marked open at each margin, when measured.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interpretive_spans: Option<InterpretiveSpans>,
    /// How often the key held at the moment is open, and how often it is right when open and when settled.
    /// Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_status: Option<KeyStatusCounts>,
    /// The practical verdicts on the reading ranked first at the end and on the reading at the time. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practical: Option<PracticalCounts>,
    /// The low and high ends of the 95% interval of each practical category's share of the reading ranked first at the end,
    /// in percent, from resampling the set's pieces. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practical_intervals: Option<Vec<(f64, f64)>>,
    /// The practical verdicts on the readings offered once settled. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<OfferedCounts>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PieceRecord {
    pub id: String,
    pub frames: u64,
    pub seconds: f64,
    /// Where the piece's experts differ, how often both their readings are offered. Older runs and pieces with one
    /// analysis lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coverage: Option<PieceCoverage>,
    /// The counts behind the piece's settled key changes per bar and share of open frames.
    /// Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stability: Option<PieceStability>,
    /// The counts behind the piece's offer delay shares, for each of `DELAY_LAYERS`, when measured.
    /// Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer_delays: Option<Vec<PieceDelays>>,
    /// The counts behind the piece's cadence and phrase figures, when measured. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure: Option<PieceClosure>,
    /// The piece's practical verdicts. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practical: Option<PracticalCounts>,
    /// The practical verdicts on the readings offered once settled. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<OfferedCounts>,
    /// The readings offered once settled at each labelled frame, with their verdicts. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_lists: Option<OfferedLists>,
    /// The keys and chords offered by layer once settled, after the first of each, by verdict. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_alternatives: Option<LayerAlternatives>,
}

/// Counts behind how often both experts' readings are offered where they differ, in one piece.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PieceCoverage {
    /// The counts with each layer offered on its own. Older runs lack them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<LayerCoverage>,
    /// Where the experts give the same reading, how often a reading offered once settled keeps it.
    /// Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SharedReading>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunRecord {
    pub label: String,
    pub timestamp: u64,
    pub seconds: f64,
    pub settings: BTreeMap<String, f64>,
    pub weights: BTreeMap<String, f32>,
    /// The rule parameters set away from their defaults, by `<rule id>.<parameter name>`.
    /// Older runs lack them.
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
    pub sets: Vec<SetRecord>,
    pub pieces: Vec<PieceRecord>,
}

/// Aggregates results for each named set, frame by frame, and for all pieces.
pub fn summarize(results: &[PieceResult], set_names: &[String]) -> Vec<SetRecord> {
    let mut names: Vec<String> = set_names.to_vec();
    names.push("all".into());
    names.iter().map(|name| summarize_set(results, name)).filter(|s| s.pieces > 0).collect()
}

fn summarize_set(results: &[PieceResult], name: &str) -> SetRecord {
    let members: Vec<&PieceResult> =
        results.iter().filter(|r| name == "all" || r.sets.iter().any(|s| s == name)).collect();
    let mut agreement: Option<Agreement> = None;
    let mut delays: Option<OfferDelays> = None;
    let mut stability = Stability::default();
    let mut calibration: Option<Calibration> = None;
    let mut interpretive: Option<InterpretiveSpans> = None;
    let mut key_status = KeyStatusCounts::default();
    let mut practical = PracticalCounts::default();
    let mut offered = OfferedCounts::default();
    for result in &members {
        offered.merge(&result.offered);
        practical.merge(&result.practical);
        stability.merge(&result.stability);
        key_status.merge(&result.key_status);
        if let Some(piece) = &result.calibration {
            calibration.get_or_insert_with(Calibration::default).merge(piece);
        }
        if let Some(piece) = &result.interpretive_spans {
            interpretive.get_or_insert_with(InterpretiveSpans::default).merge(piece);
        }
        if let Some(piece_delays) = &result.offer_delays {
            let merged = delays.get_or_insert_with(Default::default);
            merged.iter_mut().zip(piece_delays).for_each(|(set, piece)| set.merge(piece));
        }
        if let Some(piece_agreement) = &result.agreement {
            agreement.get_or_insert_with(Agreement::default).merge(piece_agreement);
        }
    }
    SetRecord {
        name: name.to_string(),
        pieces: members.len(),
        frames: practical.frames,
        agreement: agreement.map(|a| a.summary()),
        offer_delays: delays
            .map(|d| d.iter().zip(DELAY_LAYERS).map(|(l, layer)| l.summary(layer.feature())).collect()),
        revision_window: quantiles(&members.iter().filter_map(|r| r.revision_window).collect::<Vec<_>>()),
        stability: Some(stability),
        calibration,
        interpretive_spans: interpretive,
        key_status: Some(key_status),
        practical: Some(practical),
        practical_intervals: share_intervals(&members.iter().map(|r| &r.practical).collect::<Vec<_>>()),
        offered: Some(offered),
    }
}

pub fn piece_records(results: &[PieceResult]) -> Vec<PieceRecord> {
    let record = |r: &PieceResult| PieceRecord {
        id: r.id.clone(),
        frames: r.practical.frames,
        seconds: r.seconds,
        coverage: r
            .agreement
            .as_ref()
            .map(|a| PieceCoverage { layers: Some(a.layers.clone()), shared: Some(a.shared.clone()) }),
        stability: Some(PieceStability::of(r)),
        offer_delays: r.offer_delays.as_ref().map(|d| d.iter().map(PieceDelays::of).collect()),
        closure: r.closure,
        practical: Some(r.practical.clone()),
        offered: Some(r.offered.clone()),
        offered_lists: Some(r.offered_lists.clone()),
        layer_alternatives: Some(r.layer_alternatives.clone()),
    };
    results.iter().map(record).collect()
}

/// Prints, for each set whose figures AugmentedNet publishes, how often the reading ranked first at the end is exactly
/// the main expert's label, beside AugmentedNet's figure. This is the one comparison made by exact match, since that
/// is how the published systems report their figures.
pub fn print_published(sets: &[SetRecord]) {
    let published: Vec<(&SetRecord, f64)> = sets
        .iter()
        .filter_map(|set| Some((set, AUGMENTEDNET_REFERENCE.iter().find(|(n, _)| *n == set.name)?.1[5])))
        .collect();
    if published.is_empty() {
        return;
    }
    println!(
        "
exact match with the expert's label, as the published systems report it (%)"
    );
    println!("{:<28} {:>8} {:>13}", "", "harmo", "AugmentedNet");
    for (set, reference) in published {
        println!("{:<28} {:>8.1} {:>13.1}", set.name, exact_share(set), 100.0 * reference);
    }
}

/// Returns the share of the frames, in percent, where the reading ranked first at the end is exactly the main
/// expert's label.
pub fn exact_share(set: &SetRecord) -> f64 {
    let Some(practical) = &set.practical else {
        return f64::NAN;
    };
    100.0 * practical.main[Kind::Exact.index()] as f64 / practical.frames.max(1) as f64
}

/// Prints, for each set with two experts, how often both their readings are offered where they differ, and how much
/// of their difference each of several equivalences accounts for.
pub fn print_agreement(sets: &[SetRecord]) {
    for set in sets {
        let Some(summary) = &set.agreement else {
            continue;
        };
        println!(
            "
where two experts differ: {}",
            set.name
        );
        print_layers("two bars on", summary.layers.as_ref());
        print_practice(summary.practice.as_ref());
    }
}

/// Prints how many of the frames where the experts' labels differ, with some equivalences left out, each of them
/// makes written differently: bass practice, level of detail, the cadential six-four, the dominant, tonicization and
/// pivot placement.
fn print_practice(summary: Option<&PracticeSummary>) {
    let Some(summary) = summary else {
        return;
    };
    let explained: Vec<String> = summary
        .explained
        .iter()
        .map(|(name, frames)| format!("{name} {frames} ({:.1}%)", 100.0 * summary.share(name)))
        .collect();
    let title = format!("{} frames, written differently by", summary.disagreements);
    println!("{title:<40} {}", explained.join("  "));
}

/// Prints how often both readings are offered with each layer offered on its own,
/// and the mean number offered in each layer.
fn print_layers(title: &str, summary: Option<&LayerSummary>) {
    let Some(summary) = summary else {
        return;
    };
    let cells: Vec<String> = LAYERS
        .iter()
        .enumerate()
        .map(|(l, name)| {
            format!("{name} {:.1} (n {:.2})", 100.0 * summary.coverage[l], summary.mean_offered[l])
        })
        .collect();
    println!("{:<40} {}", format!("{title}: both offered"), cells.join("  "));
}

/// Prints, for each set, the median and 90th percentile of the revision window
/// and how often the key and chord change per bar.
pub fn print_listener(sets: &[SetRecord]) {
    println!(
        "\n{:<28} {:>9} {:>9}   changes per bar: key expert/at the time/at the end/settled, chord expert/at the time/at the end",
        "revision window (quarters)", "median", "90%"
    );
    for set in sets {
        let window = set
            .revision_window
            .as_ref()
            .map_or(String::new(), |q| format!("{:>9.1} {:>9.1}", q.values[2], q.values[4]));
        let changes = set.stability.map_or(String::new(), |s| per_bar(&s));
        println!("{:<28} {window:>19}   {changes}", set.name);
    }
}

fn per_bar(stability: &Stability) -> String {
    let bars = stability.bars.max(1) as f64;
    let rate = |count: u64| format!("{:.2}", count as f64 / bars);
    let (e, n, t) = (stability.expert, stability.now, stability.top);
    format!(
        "{}/{}/{}/{}  {}/{}/{}",
        rate(e.key),
        rate(n.key),
        rate(t.key),
        rate(stability.settled_key),
        rate(e.chord),
        rate(n.chord),
        rate(t.chord)
    )
}

/// Prints the CPU time summed over pieces for each part of the evaluation.
pub fn print_timing(results: &[PieceResult]) {
    let sum = |part: fn(&PieceResult) -> f64| results.iter().map(part).sum::<f64>();
    println!(
        "CPU seconds summed over pieces: search {:.2}, offering by layer {:.2}, offering settled {:.2}, whole evaluation {:.2}",
        sum(|r| r.timing.search),
        sum(|r| r.timing.layers),
        sum(|r| r.timing.settled),
        sum(|r| r.seconds)
    );
    let parts: SearchTiming = results.iter().map(|r| &r.timing.search_parts).sum();
    let [chord, key, shared] = parts.shares().map(|share| 100.0 * share);
    println!(
        "search by layer: chord {:.2} ({chord:.0}%), key {:.2} ({key:.0}%), shared {:.2} ({shared:.0}%)",
        parts.chord, parts.key, parts.shared
    );
    let slices = results.iter().map(|r| r.slices).sum::<usize>().max(1) as f64;
    let (hypotheses, chord_hypotheses) =
        (sum(|r| r.timing.hypotheses as f64), sum(|r| r.timing.chord_hypotheses as f64));
    println!(
        "search kept per slice: {:.1} key hypotheses, {:.1} chord hypotheses",
        hypotheses / slices,
        chord_hypotheses / slices
    );
    print_fit(results);
}

/// Prints what the trial basis of keeping by fit did, where it was used.
fn print_fit(results: &[PieceResult]) {
    let fitted: Vec<(&PieceResult, crate::engine::fit::FitStats)> =
        results.iter().filter_map(|r| r.timing.fit.map(|f| (r, f))).collect();
    if fitted.is_empty() {
        return;
    }
    let total =
        |part: fn(&crate::engine::fit::FitStats) -> u64| fitted.iter().map(|(_, f)| part(f)).sum::<u64>();
    let stopped: Vec<&(&PieceResult, crate::engine::fit::FitStats)> =
        fitted.iter().filter(|(_, f)| f.stop.is_some()).collect();
    let most = fitted.iter().map(|(_, f)| f.most_held).max().unwrap_or(0);
    println!(
        "kept by fit: dropped {} for the chord, {} for the key; merged {}; {} slices fitted by nothing; most held {}",
        total(|f| f.chord_drops),
        total(|f| f.key_drops),
        total(|f| f.merged),
        total(|f| f.unfitted_slices),
        most
    );
    println!(
        "safety stop reached in {} of {} pieces (analysed by score instead)",
        stopped.len(),
        fitted.len()
    );
    let mut census = crate::engine::fit_census::Census::default();
    fitted.iter().filter(|(_, f)| f.stop.is_none()).for_each(|(_, f)| census.sum(&f.census));
    let per = |n: u64| n as f64 / census.slices.max(1) as f64;
    let shares = |counts: &[u64; 4], of: u64| {
        let text: Vec<String> =
            counts.iter().map(|&n| format!("{:.1}", 100.0 * n as f64 / of.max(1) as f64)).collect();
        text.join("/")
    };
    println!(
        "beam per slice: {:.1} hypotheses, {:.1} keys, {:.1} chords, {:.1} readings; {:.1} beyond the margin of 3.5",
        per(census.held),
        per(census.keys),
        per(census.chords),
        per(census.readings),
        per(census.beyond)
    );
    println!(
        "  by category, diatonic/mixture/chromatic/applied (%): all {}, beyond the margin {}",
        shares(&census.by_category, census.held),
        shares(&census.beyond_by_category, census.beyond)
    );
    println!(
        "  by key, the best's/closely related/parallel/other (%): all {}, beyond the margin {}",
        shares(&census.by_relation, census.held),
        shares(&census.beyond_by_relation, census.beyond)
    );
    println!(
        "  not diatonic, in a key the segment before is not in (%): all {:.1}, beyond the margin {:.1}",
        100.0 * census.unprepared as f64 / census.held.max(1) as f64,
        100.0 * census.beyond_unprepared as f64 / census.beyond.max(1) as f64
    );
    for (result, stats) in stopped {
        let (slice, held) = stats.stop.unwrap_or_default();
        println!("  stopped: {} at slice {} of {}, holding {}", result.id, slice, result.slices, held);
    }
}

/// Prints, for each set, the share of the music where the reading ranked first at the end is written differently,
/// by the equivalence that makes it so.
pub fn print_equivalence_credits(sets: &[SetRecord]) {
    let names: Vec<&str> = EQUIVALENCES.iter().map(|e| e.name()).collect();
    println!("\n{:<28} {}{:>9}", "written differently, by equivalence (%)", header(&names), "total");
    for set in sets {
        let Some(credits) = set.practical.as_ref().map(|p| &p.rewritten) else {
            continue;
        };
        let shares: Vec<f64> =
            names.iter().map(|n| *credits.get(*n).unwrap_or(&0) as f64 / set.frames.max(1) as f64).collect();
        println!("{:<28} {}{}", set.name, percentages(&shares), percentages(&[shares.iter().sum()]));
    }
}

fn header(features: &[&str]) -> String {
    features.iter().map(|f| format!("{f:>9}")).collect()
}

fn percentages(values: &[f64]) -> String {
    values.iter().map(|v| format!("{:>9.1}", v * 100.0)).collect()
}

pub fn save(record: &RunRecord, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load(path: &Path) -> Result<RunRecord, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_records_saved_with_the_old_measures_still_load() {
        let json = r#"{"name": "tune", "pieces": 1, "frames": 8, "rates": [0.5], "mean_offered": 2.0,
            "agreement": {"analyst_agreement": [0.5], "consensus_rate": [0.5], "mean_offered": 2.0}}"#;
        let record: SetRecord = serde_json::from_str(json).unwrap();
        assert!(record.agreement.is_some_and(|a| a.layers.is_none()));
    }

    #[test]
    fn set_records_without_key_status_still_load() {
        let json = r#"{"name": "tune", "pieces": 1, "frames": 8, "rates": [0.5], "agreement": null}"#;
        let record: SetRecord = serde_json::from_str(json).unwrap();
        assert_eq!(record.key_status, None);
    }
}
