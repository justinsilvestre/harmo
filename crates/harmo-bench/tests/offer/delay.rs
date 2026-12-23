use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::Analysis;
use harmo::engine::search::{Config, analyze};
use harmo::offers::config::OfferConfig;
use harmo::pitch::tpc_from_name;
use harmo::rules::default_rules;
use harmo::score::frames::FRAME;
use harmo::score::frames::frame_slices;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::{ExpertEquivalents, FrameSounds};
use harmo_bench::offer::delay::*;
use harmo_bench::runner::BenchPiece;
use harmo_bench::runner::EvalConfig;
use harmo_bench::runner::offered_frames;
use std::path::Path;

fn piece(labels: impl Fn(&Analysis, &BenchPiece) -> Vec<Option<Label>>) -> (Analysis, BenchPiece) {
    let score = read_score(Path::new("../../tests/fixtures/cadence.musicxml")).unwrap();
    let slices = slice_score(&score);
    let frames = (score.end() / FRAME).ceil() as usize;
    let sounds = FrameSounds::new(&slices, &frame_slices(&slices, frames));
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &Config::default());
    let mut piece = BenchPiece {
        id: "cadence".into(),
        sets: vec![],
        slices,
        measures: score.measures,
        analyses: vec![("main".into(), vec![None; frames])],
        sounds,
        equivalents: vec![],
        cadence_labels: None,
        phrase_ends: None,
        second_phrase_ends: None,
        melody: vec![],
        surface: vec![None; frames],
        thin: vec![false; frames],
    };
    let labels = labels(&analysis, &piece);
    piece.equivalents = vec![ExpertEquivalents::new(&labels, &piece.sounds)];
    piece.analyses[0].1 = labels;
    (analysis, piece)
}

fn summary(analysis: &Analysis, piece: &BenchPiece, layer: usize) -> DelaySummary {
    offer_delays(analysis, piece, &EvalConfig::default())[layer].summary(DELAY_LAYERS[layer].feature())
}

fn rn_summary(analysis: &Analysis, piece: &BenchPiece) -> DelaySummary {
    summary(analysis, piece, 0)
}

fn remote() -> Label {
    Label::new(
        Key::parse("F#", "major").unwrap(),
        None,
        Chord::new(tpc_from_name("C#").unwrap(), Quality::Major),
        tpc_from_name("C#").unwrap(),
    )
}

/// The piece labelled at every frame with the first reading offered there, by the music heard so far. A reading held but
/// kept from the moment by a note that speaks for another chord is not offered at all.
fn offered_at_once() -> (Analysis, BenchPiece) {
    let lag_zero = EvalConfig {
        offers: OfferConfig { offer_lag: 0.0, ..OfferConfig::default() },
        ..EvalConfig::default()
    };
    piece(|a, p| {
        let offered = offered_frames(a, p, p.analyses[0].1.len(), &lag_zero);
        offered.iter().map(|readings| readings.first().copied()).collect()
    })
}

#[test]
fn readings_offered_at_once_are_offered_within_a_beat() {
    let (analysis, piece) = offered_at_once();
    assert_eq!(rn_summary(&analysis, &piece).within_beat, 1.0);
}

#[test]
fn keys_offered_at_once_are_offered_by_layer_within_a_beat() {
    let (analysis, piece) = offered_at_once();
    assert_eq!(summary(&analysis, &piece, 1).within_beat, 1.0);
}

#[test]
fn chords_offered_at_once_are_offered_by_layer_within_a_beat() {
    let (analysis, piece) = offered_at_once();
    assert_eq!(summary(&analysis, &piece, 2).within_beat, 1.0);
}

#[test]
fn a_reading_the_music_never_suggests_is_not_offered() {
    let (analysis, piece) = piece(|_, p| vec![Some(remote()); p.analyses[0].1.len()]);
    assert_eq!(rn_summary(&analysis, &piece).not_offered, 1.0);
}

#[test]
fn a_key_the_music_never_suggests_is_not_offered_by_layer() {
    let (analysis, piece) = piece(|_, p| vec![Some(remote()); p.analyses[0].1.len()]);
    assert_eq!(summary(&analysis, &piece, 1).not_offered, 1.0);
}

#[test]
fn delays_count_toward_every_threshold_they_meet() {
    let mut delays = LayerDelays::default();
    delays.add(Some(0.0), 1.0, 4.0);
    delays.add(Some(3.0), 1.0, 4.0);
    delays.add(None, 1.0, 4.0);
    let summary = delays.summary("full");
    assert_eq!((summary.within_beat, summary.within_bar), (1.0 / 3.0, 2.0 / 3.0));
}

#[test]
fn median_is_taken_over_offered_labels_only() {
    let mut delays = LayerDelays::default();
    delays.add(Some(0.0), 1.0, 4.0);
    delays.add(Some(2.0), 1.0, 4.0);
    delays.add(None, 1.0, 4.0);
    assert_eq!(delays.summary("full").median, Some(1.0));
}
