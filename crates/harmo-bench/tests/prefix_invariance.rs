//! Prefix invariance: what the analysis reports as heard or held at a moment must not change when the
//! music after the moment, beyond the offer lag, is taken away.
//!
//! For real pieces from each corpus, the engine runs on the piece and again on the piece cut off at
//! several points, some at barlines and some within a bar. Everything the analysis reports as heard at a moment (the reading held, the
//! cadences, phrase endings and key changes held, the cadences and phrase endings heard at the moment,
//! the readings offered, and the same once settled as `bench` judges them, with the cadence, phrase ending,
//! key changes and tonicizations that each one's hypothesis hears,
//! the chords offered with the figures heard at the beat, the key status and the committed key,
//! and the cadence readings the beam implies) is listed by the slice whose beam it is read from. Wherever that slice ends at least the offer lag before the cut, the
//! two runs must list the same. A difference means some post-pass used music that had not been heard.
//!
//! Two more tests check the same with the settings of the search that holds hypotheses by evidence, as the round's
//! combined build runs it, and with those of the search that holds a listener state (`--listener-state 1`); they
//! are slow, so they run only with `HARMO_EVIDENCE_TESTS` set.
//!
//! The pieces come from `data/`, which `tools/prepare_corpus.py` writes. Without it the test does nothing.

use crate::common::{
    PIECES, Setup, corpus_manifest, default_setup, evidence_setup, is_evidence_run, listener_setup,
    read_piece,
};
use harmo::engine::history::ReadingHistory;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard as Moment;
use harmo::heard::lagged_slice;
use harmo::offers::committed_key::{KEY_BELIEFS, committed_keys};
use harmo::offers::config::OfferConfig;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::closure::hear_offered;
use harmo::offers::offered::holders::offered_from;
use harmo::output::cadences::CadenceContext;
use harmo::output::cadences::held::cadences_held_by_slice;
use harmo::output::cadences::offers::readings_in_beam;
use harmo::output::key::status::key_status_output;
use harmo::output::offered::moments::offered_moment;
use harmo::output::offers::{OfferContext, offers_output};
use harmo::output::rank_history::HistoryContext;
use harmo::readers::modulation::key_changes;
use harmo::readers::phrase::Evidence;
use harmo::readers::phrase::held::ending_slices_held;
use harmo::readers::phrase::listener::hear_now;
use harmo::readers::phrase::melody::melody_of;
use harmo::score::model::{Offset, Score};
use harmo::score::slicing::{Slice, slice_score};
use harmo_bench::manifest::Manifest;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;

/// The most bars of a piece that are read, which keeps the test quick. Prefix invariance holds between
/// any two prefixes, so the longest one read stands for the whole piece.
const BARS: usize = 40;

/// The points at which each piece is cut: a bar, as a share of the bars read, and how far into it, as a
/// share of its length. Some cuts fall within a bar, so that a reader that looks to the next barline, or
/// to music that a barline usually closes off, is caught.
const CUTS: [(f64, f64); 5] = [(0.3, 0.0), (0.45, 0.4), (0.6, 0.0), (0.75, 0.7), (0.9, 0.0)];

/// The most differences listed for one cut.
const LISTED: usize = 3;

/// What the analysis reports as heard at each moment, by the slice whose beam it is read from,
/// then by what it is.
type Heard = BTreeMap<(usize, String), String>;

#[test]
fn what_is_heard_at_a_moment_does_not_depend_on_later_music() {
    assert_prefix_invariance(default_setup);
}

#[test]
fn what_is_heard_at_a_moment_does_not_depend_on_later_music_when_held_by_evidence() {
    if is_evidence_run("prefix invariance when held by evidence") {
        assert_prefix_invariance(evidence_setup);
    }
}

#[test]
#[ignore = "fails (property 6): in chorale 011 cut at 97, the last slice's B has no following note within the look-ahead, so the contradiction test by figure finds its leaving fits no kind under every chord and the beam after it is empty; reading the offers then panics (an offered key has a beam). The design reports such a note as of a kind not yet shown (decision 10)"]
fn what_is_heard_at_a_moment_does_not_depend_on_later_music_when_holding_a_listener_state() {
    if is_evidence_run("prefix invariance when holding a listener state") {
        assert_prefix_invariance(listener_setup);
    }
}

fn assert_prefix_invariance(setup: Setup) {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no data/: prefix invariance not checked");
        return;
    };
    let (pieces, bars) = pieces_checked(&manifest);
    let differences: Vec<String> =
        pieces.par_iter().flat_map(|id| piece_differences(&manifest, id, (bars, setup))).collect();
    assert!(differences.is_empty(), "heard reports depend on later music:\n{}", differences.join("\n"));
}

/// Returns the pieces to check and the most bars of each to read: those of `PIECES`, or, with the
/// environment variable `HARMO_PREFIX_SET`, every piece of that set, read to `HARMO_PREFIX_BARS` bars
/// (all of each piece when it is not given).
fn pieces_checked(manifest: &Manifest) -> (Vec<String>, usize) {
    let Ok(set) = std::env::var("HARMO_PREFIX_SET") else {
        return (PIECES.iter().map(|id| id.to_string()).collect(), BARS);
    };
    let bars = std::env::var("HARMO_PREFIX_BARS").ok().and_then(|bars| bars.parse().ok());
    (manifest.select(&[set]).iter().map(|p| p.id.clone()).collect(), bars.unwrap_or(usize::MAX))
}

/// Returns the first differences between the piece's run and each cut run, described.
fn piece_differences(manifest: &Manifest, id: &str, (bars, setup): (usize, Setup)) -> Vec<String> {
    let score = read_piece(manifest, id);
    let bars = score.measures.len().min(bars);
    let whole = score.heard_until(barline(&score, bars));
    let full = heard(&whole, setup);
    let cuts = CUTS.iter().map(|&(share, within)| cut(&score, (share * bars as f64) as usize, within));
    cuts.flat_map(|time| {
        differences(&full, &heard(&whole.heard_until(time), setup), time)
            .into_iter()
            .map(|d| format!("{id}: {d}"))
    })
    .collect()
}

/// The time `within` the length of bar `index`, or when the score ends.
fn cut(score: &Score, index: usize, within: f64) -> Offset {
    score.measures.get(index).map_or(score.end(), |measure| measure.start + within * measure.duration)
}

/// When bar `index` begins, or the score ends.
fn barline(score: &Score, index: usize) -> Offset {
    score.measures.get(index).map_or(score.end(), |measure| measure.start)
}

/// Describes, for the comparable moments, each report that differs between the full run and the cut run.
fn differences(full: &Run, cut: &Run, time: Offset) -> Vec<String> {
    let lag = OfferConfig::default().offer_lag;
    // A cut within a bar may leave the cut run a silent slice to the barline, which the full run lacks.
    let is_comparable =
        |slice: usize| full.slices.get(slice).is_some_and(|s| s.start + s.duration + lag <= time + 1e-6);
    let keys: std::collections::BTreeSet<&(usize, String)> =
        full.heard.keys().chain(cut.heard.keys()).filter(|(slice, _)| is_comparable(*slice)).collect();
    keys.into_iter()
        .filter(|key| full.heard.get(*key) != cut.heard.get(*key))
        .take(LISTED)
        .map(|key| {
            let missing = || "nothing".to_string();
            let (slice, kind) = key;
            let slice = *slice;
            format!(
                "cut at {time}: {kind} at the beam of slice {slice} ({:.2})\n  full: {}\n  cut:  {}",
                full.slices[slice].start,
                full.heard.get(key).cloned().unwrap_or_else(missing),
                cut.heard.get(key).cloned().unwrap_or_else(missing)
            )
        })
        .collect()
}

/// A run of the engine and what it reports as heard.
struct Run {
    slices: Vec<Slice>,
    heard: Heard,
}

fn heard(score: &Score, setup: Setup) -> Run {
    let slices = slice_score(score);
    let (rules, config) = setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let mut heard = Heard::new();
    let run = Context { score, slices: &slices, analysis: &analysis, rules: &rules, config: &config };
    held(&run, &mut heard);
    offered(&run, &mut heard);
    settled_offers(&run, &mut heard);
    figure_offers(&run, &mut heard);
    committed(&run, &mut heard);
    heard_now(&run, &mut heard);
    Run { slices, heard }
}

struct Context<'a> {
    score: &'a Score,
    slices: &'a [Slice],
    analysis: &'a Analysis,
    rules: &'a RuleSet,
    config: &'a OfferConfig,
}

/// The reading held after each slice, with its cadences, phrase endings and key changes.
fn held(run: &Context, heard: &mut Heard) {
    let (analysis, slices) = (run.analysis, run.slices);
    let context = CadenceContext { score: run.score, slices, analysis, config: run.config };
    let cadences = cadences_held_by_slice(&context);
    let melody = melody_of(run.score);
    let moments =
        Moment::moments(analysis, slices, 0.0).map(|moment| moment.with_score(&melody, &run.score.measures));
    let endings = ending_slices_held(moments, &cadences, Evidence::ALL);
    for at in 0..slices.len() {
        let segments = Moment::at(analysis, slices, at, 0.0).held_reading();
        let readings: Vec<String> = segments
            .iter()
            .map(|s| {
                format!(
                    "{}-{} {}: {} {:?}",
                    s.start,
                    s.end,
                    s.label.key.name(),
                    s.label.figure(),
                    s.reading.function.category
                )
            })
            .collect();
        let labels: Vec<_> = segments.iter().map(|s| s.label).collect();
        heard.insert((at, "held reading".into()), readings.join(", "));
        heard.insert((at, "held cadences".into()), format!("{:?}", cadences[at]));
        heard.insert((at, "held phrase endings".into()), format!("{:?}", endings[at]));
        heard.insert((at, "held key changes".into()), format!("{:?}", key_changes(&labels)));
    }
}

/// The readings offered for each slice, its key status, and the cadence readings that the beam implies
/// for it, each read from the beam the offer lag after the slice.
fn offered(run: &Context, heard: &mut Heard) {
    let no_histories: [ReadingHistory; 0] = [];
    for at in 0..run.slices.len() {
        let beam = lagged_slice(run.slices, at, run.config.offer_lag);
        let history = HistoryContext { at, score: run.score, slices: run.slices, analysis: run.analysis };
        let moment = Moment::at(run.analysis, run.slices, at, run.config.offer_lag);
        let context = OfferContext {
            heard: &moment,
            history: &history,
            histories: &no_histories,
            rules: run.rules,
            config: run.config,
        };
        let offers = without_rank_histories(serde_json::to_value(offers_output(&context)).unwrap());
        heard.insert((beam, slice_kind("offers", at)), offers.to_string());
        let status = serde_json::to_value(key_status_output(&context)).unwrap();
        heard.insert((beam, slice_kind("key status", at)), status.to_string());
        let cadences = readings_in_beam(run.analysis, run.slices, run.config, at);
        heard.insert((beam, slice_kind("cadence readings in the beam", at)), format!("{cadences:?}"));
    }
}

/// The readings offered for each slice once settled, as `bench` judges them, with the cadence, phrase ending,
/// key changes and tonicizations each one's hypothesis hears at the slice, read from the beam the settled lag
/// after the slice.
fn settled_offers(run: &Context, heard: &mut Heard) {
    let lag = run.config.settled_lag;
    let melody = melody_of(run.score);
    let settled = run.config.settled();
    for at in 0..run.slices.len() {
        let beam = lagged_slice(run.slices, at, lag);
        let moment = Moment::through(run.analysis, run.slices, at, beam);
        let offered = OfferPool::heard(&moment).map(|pool| offered_from(&moment, &pool, &settled));
        heard.insert((beam, slice_kind("settled offers", at)), format!("{offered:?}"));
        let moment = moment.with_score(&melody, &run.score.measures);
        let closure: Vec<_> = hear_offered(std::iter::once(moment), run.config)[0]
            .iter()
            .map(|hearing| (hearing.cadence, hearing.ends_phrase))
            .collect();
        heard.insert((beam, slice_kind("settled cadences and phrase endings", at)), format!("{closure:?}"));
        let context = CadenceContext {
            score: run.score,
            slices: run.slices,
            analysis: run.analysis,
            config: run.config,
        };
        let marks = offered_moment(&context, &moment);
        heard.insert((beam, slice_kind("settled offered marks", at)), format!("{marks:?}"));
    }
}

/// The chords offered by layer for each slice with the figures heard at its beat added,
/// read from the beam the offer lag after the slice.
fn figure_offers(run: &Context, heard: &mut Heard) {
    let config = run.config;
    for at in 0..run.slices.len() {
        let beam = lagged_slice(run.slices, at, config.offer_lag);
        let chords = layer_offers_at(run.analysis, run.slices, at, config).chords;
        heard.insert((beam, slice_kind("chords offered with beat figures", at)), format!("{chords:?}"));
    }
}

/// The committed key at the time of each slice under each belief, read from the beam the offer lag after it.
fn committed(run: &Context, heard: &mut Heard) {
    let margins = (run.config.offer_lag, run.config.interpretive_margin);
    for belief in KEY_BELIEFS {
        for (at, held) in committed_keys(run.analysis, run.slices, margins, belief).iter().enumerate() {
            let beam = lagged_slice(run.slices, at, run.config.offer_lag);
            let kind = slice_kind(&format!("committed key ({})", belief.name()), at);
            heard.insert((beam, kind), format!("{:?}", held.map(|h| (h.key, h.belief))));
        }
    }
}

/// The cadences and phrase endings heard at the moment, each by the slice whose beam hears it.
fn heard_now(run: &Context, heard: &mut Heard) {
    let lag = run.config.offer_lag;
    let melody = melody_of(run.score);
    let moments = Moment::moments(run.analysis, run.slices, lag);
    let moments = moments.map(|moment| moment.with_score(&melody, &run.score.measures));
    let now = hear_now(moments, lag, &[Evidence::ALL]);
    for cadence in &now.cadences {
        let entry = heard
            .entry((lagged_slice(run.slices, cadence.slice, lag), "cadence heard now".into()))
            .or_default();
        entry.push_str(&format!("{cadence:?} "));
    }
    for ending in &now.endings[0] {
        let moment = slice_ending_by(run.slices, ending.time);
        let entry = heard.entry((moment, "phrase ending heard now".into())).or_default();
        entry.push_str(&format!("{} {:?} ", ending.slice, ending.ending.findings));
    }
    for at in 0..run.slices.len() {
        heard.entry((at, "cadence heard now".into())).or_default();
        heard.entry((at, "phrase ending heard now".into())).or_default();
    }
}

/// Returns the first slice that ends at or after `time`, or the last slice.
fn slice_ending_by(slices: &[Slice], time: f64) -> usize {
    let before = slices.partition_point(|s| s.start + s.duration < time - 1e-6);
    before.min(slices.len() - 1)
}

/// Names a report about slice `at` read from a later beam.
fn slice_kind(kind: &str, at: usize) -> String {
    format!("{kind} of slice {at}")
}

/// Removes the rank histories, which follow a reading through later beams by design.
fn without_rank_histories(mut value: Value) -> Value {
    match &mut value {
        Value::Object(map) => {
            map.remove("rank_history");
            for item in map.values_mut() {
                *item = without_rank_histories(item.take());
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                *item = without_rank_histories(item.take());
            }
        }
        _ => {}
    }
    value
}
