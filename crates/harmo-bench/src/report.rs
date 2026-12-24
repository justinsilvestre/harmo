//! Summarizes evaluation results by benchmark set, prints them, and saves them as run records.

pub mod checks;
pub mod committed_key;
pub mod headline;
pub mod key_status;
pub mod offer_delay;
pub mod one_point;
pub mod practical;
pub mod second_check;
pub mod summary;

use super::bootstrap::delay::PieceDelays;
use super::bootstrap::practical::share_intervals;
use super::bootstrap::stability::PieceStability;
use super::closure::counts::PieceClosure;
use super::equivalence::EQUIVALENCES;
use super::judged_offers::{JudgedOffers, SetOffers};
use super::judging_point::{ByPoint, JudgingPoint};
use super::key_status::counts::KeyStatusCounts;
use super::layer::coverage::{LAYERS, LayerSummary};
use super::metrics::{Agreement, AgreementSummary};
use super::offer::delay::{DELAY_LAYERS, DelaySummary, OfferDelays};
use super::practical::Kind;
use super::practical::counts::PracticalCounts;
use super::practice_explained::PracticeSummary;
use super::quantiles::{Quantiles, quantiles};
use super::runner::PieceResult;
use super::search_census::SearchCensus;
use super::stability::Stability;
use harmo::engine::search::timing::SearchTiming;
use harmo::offers::config::SETTLED_LAG;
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
    /// The verdicts on the readings offered, at each judging point. Runs saved when the bench judged at one point
    /// hold them for that point only (`one_point`).
    #[serde(default)]
    pub judged: ByPoint<Option<SetOffers>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PieceRecord {
    pub id: String,
    pub frames: u64,
    pub seconds: f64,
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
    /// The verdicts on the readings offered, at each judging point. Runs saved when the bench judged at one point
    /// hold them for that point only (`one_point`).
    #[serde(default)]
    pub judged: ByPoint<Option<JudgedOffers>>,
    /// What the search held after each slice. Older runs lack it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_census: Option<SearchCensus>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RunRecord {
    pub label: String,
    pub timestamp: u64,
    pub seconds: f64,
    pub settings: BTreeMap<String, f64>,
    /// Whether each rule was on, by rule id. Older runs record a weight for each rule instead, as `weights`, read
    /// here as on where it is not zero.
    #[serde(alias = "weights", default, deserialize_with = "switches_of")]
    pub switches: BTreeMap<String, bool>,
    /// The rule parameters set away from their defaults, by `<rule id>.<parameter name>`.
    /// Older runs lack them.
    #[serde(default)]
    pub params: BTreeMap<String, f64>,
    pub sets: Vec<SetRecord>,
    pub pieces: Vec<PieceRecord>,
    /// Whether the run records its rules as weights, as the scoring engine's runs do (`load`); its order figures
    /// read its lists as ordered by score where they record no groups of tied readings.
    #[serde(skip)]
    pub scored: bool,
}

impl RunRecord {
    /// How the run's lists are read where they record no groups of tied readings: as the scoring engine's, ordered
    /// by score, where the run records its rules as weights, and otherwise as an engine's that put the readings in
    /// no order, as the engine did before the order of the readings offered was decided by comparisons.
    pub fn untied(&self) -> crate::offered::order::Untied {
        match self.scored {
            true => crate::offered::order::Untied::Scored,
            false => crate::offered::order::Untied::Unordered,
        }
    }

    /// Reports whether some piece's lists at `point` record no groups of tied readings.
    pub fn lacks_ties(&self, point: JudgingPoint) -> bool {
        self.pieces.iter().any(|p| p.judged.at(point).as_ref().is_some_and(|j| j.lists.ties.is_none()))
    }

    /// Reports whether the run holds the readings offered of every piece, judged at `point`.
    pub fn is_judged_at(&self, point: JudgingPoint) -> bool {
        !self.pieces.is_empty() && self.pieces.iter().all(|piece| piece.judged.at(point).is_some())
    }

    /// Says why the run cannot be compared at `point`, or returns `None` where it holds the readings offered then.
    pub fn why_not_judged_at(&self, point: JudgingPoint) -> Option<String> {
        if self.is_judged_at(point) {
            return None;
        }
        let lag = self.settings.get("settled_lag").copied().unwrap_or(SETTLED_LAG);
        let held = JudgingPoint::ALL.into_iter().find(|&other| self.is_judged_at(other));
        Some(match held {
            Some(held) => format!(
                "it was saved when the bench judged the readings offered at one point only, {}, so it holds none \
                 judged {}",
                held.text(lag),
                point.name()
            ),
            None => "it does not hold the readings offered at each moment of every piece".to_string(),
        })
    }
}

/// Reads the rule switches of a run, or of an older run its rule weights, a weight of zero being off.
fn switches_of<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, bool>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Switch {
        On(bool),
        Weight(f64),
    }
    let recorded = BTreeMap::<String, Switch>::deserialize(deserializer)?;
    let on = |switch: Switch| match switch {
        Switch::On(on) => on,
        Switch::Weight(weight) => weight != 0.0,
    };
    Ok(recorded.into_iter().map(|(id, switch)| (id, on(switch))).collect())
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
    let mut key_status = KeyStatusCounts::default();
    let mut practical = PracticalCounts::default();
    for result in &members {
        practical.merge(&result.practical);
        stability.merge(&result.stability);
        key_status.merge(&result.key_status);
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
        key_status: Some(key_status),
        practical: Some(practical),
        practical_intervals: share_intervals(&members.iter().map(|r| &r.practical).collect::<Vec<_>>()),
        judged: ByPoint::from_fn(|point| Some(SetOffers::of(members.iter().map(|r| r.judged.at(point))))),
    }
}

pub fn piece_records(results: &[PieceResult]) -> Vec<PieceRecord> {
    let record = |r: &PieceResult| PieceRecord {
        id: r.id.clone(),
        frames: r.practical.frames,
        seconds: r.seconds,
        stability: Some(PieceStability::of(r)),
        offer_delays: r.offer_delays.as_ref().map(|d| d.iter().map(PieceDelays::of).collect()),
        closure: r.closure,
        practical: Some(r.practical.clone()),
        judged: r.judged.clone().map(Some),
        search_census: Some(r.timing.census),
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
pub fn print_agreement(sets: &[SetRecord], settled_lag: f64) {
    for set in sets {
        let Some(summary) = &set.agreement else {
            continue;
        };
        println!(
            "
where two experts differ: {}",
            set.name
        );
        for point in JudgingPoint::ALL {
            let layers = set.judged.at(point).as_ref().and_then(|judged| judged.layers.as_ref());
            print_layers(&point.text(settled_lag), layers);
        }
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
    println!("{:<48} {}", format!("{title}: both offered"), cells.join("  "));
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
        "CPU seconds summed over pieces: search {:.2}, offering and judging {:.2}, counting {:.2}, whole evaluation {:.2}",
        sum(|r| r.timing.search),
        sum(|r| r.timing.layers),
        sum(|r| r.timing.judging),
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
}

/// Prints, for each set, the share of the music where a relation on the whole label decides the verdict on the
/// reading ranked first at the end, by the relation.
pub fn print_equivalence_credits(sets: &[SetRecord]) {
    let names: Vec<&str> = EQUIVALENCES.iter().map(|e| e.name()).collect();
    println!("\n{:<28} {}{:>13}", "by whole-label relation (%)", header(&names), "total");
    for set in sets {
        let Some(credits) = set.practical.as_ref().map(|p| &p.credited) else {
            continue;
        };
        let shares: Vec<f64> =
            names.iter().map(|n| *credits.get(*n).unwrap_or(&0) as f64 / set.frames.max(1) as f64).collect();
        println!("{:<28} {}{}", set.name, percentages(&shares), percentages(&[shares.iter().sum()]));
    }
}

fn header(features: &[&str]) -> String {
    features.iter().map(|f| format!("{f:>13}")).collect()
}

fn percentages(values: &[f64]) -> String {
    values.iter().map(|v| format!("{:>13.1}", v * 100.0)).collect()
}

pub fn save(record: &RunRecord, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The scheme of practical verdicts that a run is judged by, recorded in its settings as `verdict_scheme`.
/// Scheme 2 judges each difference by its nature, in five categories (docs/measures.md); runs that record no
/// scheme were judged in four, and their counts cannot be read by this one. Scheme 4 judges a key alone more
/// strictly: the parallel minor only where the expert's chord borrows from it, and a reading that only tonicizes the
/// expert's key not where a cadence confirms that key. Scheme 5 judges the readings offered as a set, whatever
/// their order (the whole-reading and layer checks; docs/measures.md). Scheme 6 judges each reading offered within
/// the reading of the piece of the hypothesis it is offered from, not beside readings offered around it. Scheme 7
/// judges it within the reading of every hypothesis it is offered from, the best verdict counting, so that no order
/// of the hypotheses held decides which reading it is judged in. Scheme 8 judges it with every way in
/// which those hypotheses went on to the judging point: once readings were offered from the states held at the moment
/// itself, scheme 7 drew the chord of the moment out to the judging point, with no labels after it. Scheme 9 counts a
/// tonicization against a modulation only where both hear one passage within one main key, and a brief chord or a cadential
/// six-four that a reading labels only where its notes sound at the moment, and judges a reading offered with every history
/// that came to the hypotheses it is offered from, not only the one stored for each. Scheme 10 counts a seventh that a reading
/// adds, and a bass taken from where its chord begins, only where they sound within the expert's chord.
pub const VERDICT_SCHEME: f64 = 10.0;

pub fn load(path: &Path) -> Result<RunRecord, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let scheme = value.pointer("/settings/verdict_scheme").and_then(serde_json::Value::as_f64).unwrap_or(1.0);
    if scheme != VERDICT_SCHEME {
        return Err(format!(
            "{}: this run was judged by verdict scheme {scheme}, and this build judges by scheme {VERDICT_SCHEME}; \
             run the bench again to compare with it",
            path.display()
        ));
    }
    let scored = value.get("weights").is_some();
    one_point::sort_by_point(&mut value);
    let record: RunRecord = serde_json::from_value(value).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(RunRecord { scored, ..record })
}
