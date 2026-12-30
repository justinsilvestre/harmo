//! Prefix invariance: what the analysis reports as heard or held at a moment must not change when the
//! music after the time at which it says the report can be given (`Heard::given_at`) is taken away.
//!
//! For real pieces from each corpus, the engine runs on the piece and again on the piece cut off at
//! several points, some at barlines and some within a bar. Everything the analysis reports as heard at a moment (the main line, the
//! cadences, phrase endings and key changes held, the cadences and phrase endings heard at the moment,
//! the readings offered, and the same once settled as `bench` judges them, with the cadence, phrase ending,
//! key changes and tonicizations that each one's hypothesis hears,
//! the chords offered with the figures heard at the beat, the key status and the committed key,
//! and the cadence readings the beam implies) is listed by the slice whose beam it is read from.
//! Wherever what is read from that beam can be given by the cut, and the cut piece is not over at that slice,
//! the two runs must list the same.
//! A difference means that some post-pass used music that had not been heard,
//! or that a rule listened further than the search recorded (`Listened`).
//!
//! The same runs also show that the comparison notices a record that is too short: compared up to the cut as if the
//! rules had listened to nothing past the slice they judge, they must differ.
//!
//! The tests are slow, so they run only with `HARMO_EVIDENCE_TESTS` set.
//!
//! The pieces come from `data/`, which `tools/prepare_corpus.py` writes. Without it the test does nothing.

use crate::common::{PIECES, Setup, corpus_manifest, is_evidence_run, listener_setup, read_piece};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard as Moment;
use harmo::heard::lagged_slice;
use harmo::offers::committed_key::{KEY_ORDERS, committed_keys};
use harmo::offers::config::OfferConfig;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::main_line::{MainLine, spans_of};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::closure::hear_offered;
use harmo::offers::offered::holders::offered_from;
use harmo::output::beneath::beneath_of;
use harmo::output::cadences::CadenceContext;
use harmo::output::cadences::held::cadences_held_by_slice;
use harmo::output::cadences::offers::readings_in_beam;
use harmo::output::key::status::key_status_output;
use harmo::output::key_beneath::keys_beneath_of;
use harmo::output::offered::moments::offered_moment;
use harmo::output::offers::{OfferContext, OffersOutput, offers_output};
use harmo::readers::modulation::key_changes;
use harmo::score::model::{Offset, Score};
use harmo::score::slicing::{Slice, slice_score};
use harmo_bench::manifest::Manifest;
use rayon::prelude::*;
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
    if is_evidence_run("prefix invariance") {
        assert_prefix_invariance(listener_setup);
    }
}

fn assert_prefix_invariance(setup: Setup) {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no data/: prefix invariance not checked");
        return;
    };
    let (pieces, bars) = pieces_checked(&manifest);
    let found: Vec<Differences> =
        pieces.par_iter().map(|id| piece_differences(&manifest, id, (bars, setup))).collect();
    let differences: Vec<&str> = found.iter().flat_map(|d| &d.once_given).map(String::as_str).collect();
    assert!(differences.is_empty(), "heard reports depend on later music:\n{}", differences.join("\n"));
    let is_noticed = found.iter().any(|d| !d.without_look_ahead.is_empty());
    assert!(is_noticed, "a record without the rules' look-ahead would pass as well");
}

/// How the reports of a piece differ from those of the piece cut off, described.
#[derive(Default)]
struct Differences {
    /// Among the reports that can be given by the cut.
    once_given: Vec<String>,
    /// Among those read from a beam whose slice ends by the cut, which is when they could be given if the rules
    /// listened to nothing past the slice they judge.
    without_look_ahead: Vec<String>,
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

/// Returns the first differences between the piece's run and each cut run.
fn piece_differences(manifest: &Manifest, id: &str, (bars, setup): (usize, Setup)) -> Differences {
    let score = read_piece(manifest, id);
    let bars = score.measures.len().min(bars);
    let whole = score.heard_until(barline(&score, bars));
    let full = heard(&whole, setup);
    let mut found = Differences::default();
    for (share, within) in CUTS {
        let time = cut(&score, (share * bars as f64) as usize, within);
        let cut = heard(&whole.heard_until(time), setup);
        let of_piece = |d: String| format!("{id}: {d}");
        let listed = |known_at: &dyn Fn(usize) -> Offset| differences((&full, &cut), time, known_at);
        found.once_given.extend(listed(&|slice| full.given_at[slice]).into_iter().map(of_piece));
        found.without_look_ahead.extend(listed(&|slice| full.slices[slice].end()).into_iter().map(of_piece));
    }
    found
}

/// The time `within` the length of bar `index`, or when the score ends.
fn cut(score: &Score, index: usize, within: f64) -> Offset {
    score.measures.get(index).map_or(score.end(), |measure| measure.start + within * measure.duration)
}

/// When bar `index` begins, or the score ends.
fn barline(score: &Score, index: usize) -> Offset {
    score.measures.get(index).map_or(score.end(), |measure| measure.start)
}

/// Describes, for the reports read from a beam known by the cut, each that differs between the full run and the cut
/// run. `known_at` gives when what is read from the beam of a slice is known.
fn differences((full, cut): (&Run, &Run), time: Offset, known_at: &dyn Fn(usize) -> Offset) -> Vec<String> {
    // At the last slice of the cut run its music is over, which the listener to the whole piece does not hear.
    let is_comparable = |slice: usize| slice + 1 < cut.slices.len() && known_at(slice) <= time + 1e-6;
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
    /// When what is read from the beam of each slice can be given.
    given_at: Vec<Offset>,
    heard: Heard,
}

fn heard(score: &Score, setup: Setup) -> Run {
    let slices = slice_score(score);
    let (rules, config) = setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let mut heard = Heard::new();
    let line = MainLine::of(&analysis, &slices, &config);
    let run =
        Context { score, slices: &slices, analysis: &analysis, rules: &rules, config: &config, line: &line };
    held(&run, &mut heard);
    offered(&run, &mut heard);
    settled_offers(&run, &mut heard);
    figure_offers(&run, &mut heard);
    committed(&run, &mut heard);
    chords_beneath(&run, &mut heard);
    keys_beneath(&run, &mut heard);
    heard_now(&run, &mut heard);
    let given_at = Moment::moments(&analysis, &slices, 0.0).map(|moment| moment.given_at()).collect();
    Run { given_at, slices, heard }
}

struct Context<'a> {
    score: &'a Score,
    slices: &'a [Slice],
    analysis: &'a Analysis,
    rules: &'a RuleSet,
    config: &'a OfferConfig,
    line: &'a MainLine<'a>,
}

/// The main line as it stands after each slice, with its cadences and key changes.
fn held(run: &Context, heard: &mut Heard) {
    let (analysis, slices) = (run.analysis, run.slices);
    let context = CadenceContext { score: run.score, slices, analysis, config: run.config, line: run.line };
    let cadences = cadences_held_by_slice(&context);
    for (at, held_cadences) in cadences.iter().enumerate().take(slices.len()) {
        let segments = spans_of(&run.line.after(at));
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
        heard.insert((at, "main line".into()), readings.join(", "));
        heard.insert((at, "held cadences".into()), format!("{held_cadences:?}"));
        heard.insert((at, "held key changes".into()), format!("{:?}", key_changes(&labels)));
    }
}

/// The readings offered for each slice, its key status, and the cadence readings that the beam implies
/// for it, each read from the beam the offer lag after the slice.
fn offered(run: &Context, heard: &mut Heard) {
    for at in 0..run.slices.len() {
        let beam = lagged_slice(run.slices, at, run.config.offer_lag);
        let moment = Moment::at(run.analysis, run.slices, at, run.config.offer_lag);
        let context = OfferContext { heard: &moment, score: run.score, rules: run.rules, config: run.config };
        // When a slice ends is the sum of other durations where the piece is cut there, and can differ in its last
        // digits. The slice after which the offers can be given is compared.
        let offers = OffersOutput { given_at: 0.0, ..offers_output(&context) };
        let offers = serde_json::to_value(offers).unwrap();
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
    let settled = run.config.settled();
    for at in 0..run.slices.len() {
        let beam = lagged_slice(run.slices, at, lag);
        let moment = Moment::through(run.analysis, run.slices, at, beam);
        let offered = OfferPool::heard(&moment).map(|pool| offered_from(&moment, &pool, &settled));
        heard.insert((beam, slice_kind("settled offers", at)), format!("{offered:?}"));
        let moment = moment.with_bars(&run.score.measures);
        let closure: Vec<_> = hear_offered(std::iter::once(moment), run.config)[0]
            .iter()
            .map(|hearing| (hearing.cadences_now().collect::<Vec<_>>(), hearing.ends_phrase))
            .collect();
        heard.insert((beam, slice_kind("settled cadences and phrase endings", at)), format!("{closure:?}"));
        let context = CadenceContext {
            score: run.score,
            slices: run.slices,
            analysis: run.analysis,
            config: run.config,
            line: run.line,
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

/// The committed key at the time of each slice in each order, read from the beam the offer lag after it.
fn committed(run: &Context, heard: &mut Heard) {
    for order in KEY_ORDERS {
        for (at, held) in
            committed_keys(run.analysis, run.slices, run.config.offer_lag, order).iter().enumerate()
        {
            let beam = lagged_slice(run.slices, at, run.config.offer_lag);
            let kind = slice_kind(&format!("committed key ({})", order.name()), at);
            heard.insert((beam, kind), format!("{:?}", held.map(|h| (h.key, h.holders))));
        }
    }
}

/// The chords that decorate another, each by the slice whose states show it.
fn chords_beneath(run: &Context, heard: &mut Heard) {
    for found in beneath_of(run.score, (run.analysis, run.slices), run.config) {
        let kind = slice_kind("chord beneath", found.slices.0);
        let told = (&found.reading, &found.main, found.how, &found.trace);
        heard.insert((found.beam_slice, kind), format!("{told:?}"));
    }
}

/// The stretches heard within a home key, each by the slice whose states show it.
fn keys_beneath(run: &Context, heard: &mut Heard) {
    for found in keys_beneath_of(run.score, (run.analysis, run.slices), run.config) {
        let told = (
            &found.slices,
            &found.key,
            &found.home,
            &found.degree,
            found.shown_by,
            &found.chords,
            &found.trace,
        );
        let kind = slice_kind(&format!("key beneath in {}", found.home), found.slices.0);
        heard.insert((found.beam_slice, kind), format!("{told:?}"));
    }
}

/// The cadences and phrase endings heard at the moment, each by the slice whose beam hears it.
fn heard_now(run: &Context, heard: &mut Heard) {
    let lag = run.config.offer_lag;
    for cadence in run.line.cadences_at_each_moment(run.analysis, lag) {
        let entry = heard
            .entry((lagged_slice(run.slices, cadence.slice, lag), "cadence heard now".into()))
            .or_default();
        entry.push_str(&format!("{cadence:?} "));
    }
    for ending in run.line.endings_at_each_moment(run.analysis, (lag, lag)) {
        let entry = heard
            .entry((lagged_slice(run.slices, ending, lag), "phrase ending heard now".into()))
            .or_default();
        entry.push_str(&format!("{ending} "));
    }
    for at in 0..run.slices.len() {
        heard.entry((at, "cadence heard now".into())).or_default();
        heard.entry((at, "phrase ending heard now".into())).or_default();
    }
}

/// Names a report about slice `at` read from a later beam.
fn slice_kind(kind: &str, at: usize) -> String {
    format!("{kind} of slice {at}")
}
