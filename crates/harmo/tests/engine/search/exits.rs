use harmo::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use harmo::engine::layers::Layers;
use harmo::engine::model::ChordHypothesisId;
use harmo::engine::model::{Function, KeyHypothesisId, Reading};
use harmo::engine::moment::Moment;
use harmo::engine::parents::Level;
use harmo::engine::parents::hearing::{TextureAnalysis, hearings};
use harmo::engine::rule::{Hook, Rule, Topic};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::exits::*;
use harmo::engine::search::proposals::LayerScores;
use harmo::engine::search::proposals::Opening;
use harmo::engine::search::proposals::ProposedChord;
use harmo::engine::search::{Config, DetailConfig};
use harmo::engine::test_layers::{
    chord_layer_of, chord_segment, key_layer_of, key_segment, layers_of, slice_of,
};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn reading(root: &str) -> Reading {
    let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
    Reading {
        chord: Chord::new(tpc_from_name(root).unwrap(), Quality::Major),
        function: Function::diatonic(key),
    }
}

/// Puts every segment in one rival group of readings, as a member named by its chord.
fn same_group(context: &ChordRivalContext, _: &[f64]) -> Option<Rival> {
    let chord = context.segment.chord;
    let member = (chord.root as u64) << 8 | chord.quality as u64;
    Some(Rival { group: 0, member, cost: 0.0, kind: RivalKind::Reading })
}

/// Puts every segment in one rival group of levels of detail, as a member named by its chord.
fn same_detail_group(context: &ChordRivalContext, params: &[f64]) -> Option<Rival> {
    same_group(context, params).map(|rival| Rival { kind: RivalKind::Detail, ..rival })
}

fn rules(rival_hook: bool) -> RuleSet {
    rules_with_hook(rival_hook.then_some(same_group))
}

fn rules_with_hook(hook: Option<harmo::engine::chord::hooks::ChordRivalFn>) -> RuleSet {
    let rule = |hook| Rule {
        id: "test.rival",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[],
        hooks: Vec::leak(vec![Hook::Chord(ChordHook::Rival(hook))]),
    };
    RuleSet::new(hook.map(rule).into_iter().collect(), &Default::default()).unwrap()
}

/// Returns the parents that a new reading of C on slice 3 opens after,
/// from a beam of two hypotheses whose last segments end on slice 2 with the given readings
/// and scores.
fn parents(rival_hook: bool, readings: [Reading; 2], scores: [f32; 2]) -> Vec<u32> {
    let config = Config::default();
    found_parents(&rules(rival_hook), readings, scores, &config).into_iter().map(|(h, _)| h).collect()
}

/// Returns the parents, with the level at which each new segment is held,
/// that a new reading of C on slice 3 opens after, as `parents` does.
fn found_parents(
    rules: &RuleSet,
    readings: [Reading; 2],
    scores: [f32; 2],
    config: &Config,
) -> Vec<(u32, Level)> {
    found_parents_hearing(rules, readings, scores, config, None)
}

/// Returns the parents found as `found_parents` does, with what each hypothesis has heard
/// given in place of what its layers hold, when `heard` is given.
fn found_parents_hearing(
    rules: &RuleSet,
    readings: [Reading; 2],
    scores: [f32; 2],
    config: &Config,
    heard: Option<[TextureAnalysis; 2]>,
) -> Vec<(u32, Level)> {
    let mut layers = layers_of(&readings.map(key_segment), &[KeyHypothesisId::NONE; 2]);
    for (i, score) in scores.into_iter().enumerate() {
        (layers.key.hypotheses[i].score, layers.chord.hypotheses[i].reads) = (score, 2);
    }
    let slices = vec![slice_of(0.0, &[]); 4];
    let moment = Moment { slices: &slices, index: 3, layers: &layers };
    let opening = Opening {
        reading: reading("C"),
        fit: LayerScores::default(),
        chord_index: 0,
        bass: reading("C").chord.root,
        admitted: None,
    };
    let proposed = [ProposedChord {
        chord: opening.reading.chord,
        fit: 0.0,
        segment: chord_segment(opening.reading.chord),
    }];
    let mut exits = Exits::of(&moment, &[KeyHypothesisId::new(0), KeyHypothesisId::new(1)], &proposed, rules);
    exits.hearings = heard.map_or_else(|| hearings(&exits, &moment, config.history_window), Vec::from);
    let found = exits.predecessors(&opening, &moment, rules, config);
    found.iter().map(|p| (exits.keys[p.exit].hypothesis.0, p.level)).collect()
}

/// Returns the parents of a new reading of C after a beam of G, then F one point below it,
/// that have heard the given keys and key area starts and the recent chords as `chords` gives them,
/// when parents heard from another place are kept within `margin`.
fn hearing_parents(margin: f32, keys: [&str; 2], starts: [u32; 2], chords: [u64; 2]) -> Vec<u32> {
    let config = Config { hearing_parent_margin: margin, ..Config::default() };
    let hearing = |i: usize| TextureAnalysis {
        key: Key::new(tpc_from_name(keys[i]).unwrap(), Mode::Major),
        area_start: starts[i],
        chords: chords[i],
    };
    let heard = Some([hearing(0), hearing(1)]);
    let found =
        found_parents_hearing(&rules(false), [reading("G"), reading("F")], [0.0, -1.0], &config, heard);
    found.into_iter().map(|(h, _)| h).collect()
}

#[test]
fn a_reading_does_not_open_after_a_hypothesis_whose_last_segment_it_restates() {
    assert_eq!(parents(false, [reading("C"), reading("G")], [0.0, -1.0]), [1]);
}

#[test]
fn a_new_segment_also_opens_after_a_parent_whose_key_area_began_elsewhere_within_the_margin() {
    assert_eq!(hearing_parents(2.0, ["C", "C"], [0, 1], [7, 7]), [0, 1]);
}

#[test]
fn a_parent_whose_key_area_began_elsewhere_beyond_the_margin_is_merged() {
    assert_eq!(hearing_parents(0.5, ["C", "C"], [0, 1], [7, 7]), [0]);
}

#[test]
fn a_parent_whose_key_area_began_at_the_same_place_is_merged() {
    assert_eq!(hearing_parents(2.0, ["C", "C"], [1, 1], [7, 7]), [0]);
}

#[test]
fn a_parent_that_hears_other_recent_chords_is_merged() {
    assert_eq!(hearing_parents(2.0, ["C", "C"], [0, 1], [7, 8]), [0]);
}

#[test]
fn no_parent_is_kept_apart_when_the_best_parent_does_not_hold_the_key() {
    assert_eq!(hearing_parents(2.0, ["G", "C"], [0, 1], [7, 7]), [0]);
}

#[test]
fn a_reading_that_begins_a_key_area_is_not_kept_apart_by_where_the_last_one_began() {
    assert_eq!(hearing_parents(2.0, ["G", "G"], [0, 1], [7, 7]), [0]);
}

/// Returns the parents found after the beam of `parents`, G then F, under a rival hook of levels of detail.
fn detail_parents(detail_width: usize) -> Vec<(u32, Level)> {
    let config =
        Config { detail: DetailConfig { width: detail_width, ..DetailConfig::OFF }, ..Config::default() };
    found_parents(
        &rules_with_hook(Some(same_detail_group)),
        [reading("G"), reading("F")],
        [0.0, -1.0],
        &config,
    )
}

#[test]
fn a_new_segment_after_a_rival_level_of_detail_is_held_at_that_level() {
    assert_eq!(detail_parents(8), [(0, Level::Beam), (1, Level::Detail)]);
}

#[test]
fn without_room_for_another_level_of_detail_a_new_segment_after_its_rival_joins_the_beam() {
    assert_eq!(detail_parents(0), [(0, Level::Beam), (1, Level::Beam)]);
}

/// Returns the parents found after the beam of `parents`, G then F, under a rule whose rival hooks
/// put every segment in a group of levels of detail, then in a group of readings.
fn parents_of_both_kinds() -> Vec<(u32, Level)> {
    let rule = Rule {
        id: "test.rivals",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[],
        hooks: &[Hook::Chord(ChordHook::Rival(same_detail_group)), Hook::Chord(ChordHook::Rival(same_group))],
    };
    let rules = RuleSet::new(vec![rule], &Default::default()).unwrap();
    found_parents(&rules, [reading("G"), reading("F")], [0.0, -1.0], &Config::default())
}

#[test]
fn the_best_rival_of_both_kinds_stays_a_parent_in_the_beam() {
    assert_eq!(parents_of_both_kinds(), [(0, Level::Beam), (1, Level::Beam)]);
}

#[test]
fn a_new_segment_opens_after_the_best_hypothesis_alone() {
    assert_eq!(parents(false, [reading("G"), reading("F")], [0.0, -1.0]), [0]);
}

#[test]
fn a_new_segment_also_opens_after_the_best_rival_reading() {
    assert_eq!(parents(true, [reading("G"), reading("F")], [0.0, -1.0]), [0, 1]);
}

#[test]
fn a_rival_needs_another_reading() {
    assert_eq!(parents(true, [reading("G"), reading("G")], [0.0, -1.0]), [0]);
}

#[test]
fn the_same_chord_in_another_key_is_no_rival() {
    let in_g = Reading {
        function: Function::diatonic(Key::new(tpc_from_name("G").unwrap(), Mode::Major)),
        ..reading("G")
    };
    // It is found only as the parent in another key, held beside the beam, and not as a rival reading.
    let found = found_parents(&rules(true), [reading("G"), in_g], [0.0, -1.0], &Config::default());
    assert_eq!(found, [(0, Level::Beam), (1, Level::Detail)]);
}

fn in_g(root: &str) -> Reading {
    Reading {
        function: Function::diatonic(Key::new(tpc_from_name("G").unwrap(), Mode::Major)),
        ..reading(root)
    }
}

#[test]
fn a_new_segment_also_opens_after_the_best_hypothesis_in_another_key() {
    assert_eq!(parents(false, [reading("G"), in_g("D")], [0.0, -1.0]), [0, 1]);
}

/// Returns the parents found after a beam of G in C major then D in G major,
/// with `detail_width` hypotheses held at another level of detail.
fn detail_key_parents(detail_width: usize) -> Vec<(u32, Level)> {
    let detail = DetailConfig { width: detail_width, ..DetailConfig::OFF };
    let config = Config { detail, ..Config::default() };
    found_parents(&rules(false), [reading("G"), in_g("D")], [0.0, -1.0], &config)
}

#[test]
fn a_new_segment_after_a_detail_parent_in_another_key_is_held_at_another_level_of_detail() {
    assert_eq!(detail_key_parents(8), [(0, Level::Beam), (1, Level::Detail)]);
}

#[test]
fn without_room_for_another_level_of_detail_a_new_segment_after_a_parent_in_another_key_joins_the_beam() {
    assert_eq!(detail_key_parents(0), [(0, Level::Beam), (1, Level::Beam)]);
}

#[test]
fn a_parent_in_another_key_needs_another_key() {
    assert_eq!(parents(false, [reading("G"), reading("F")], [0.0, -1.0]), [0]);
}

/// Returns the position of the chord exit of each key exit, from a beam of two key hypotheses,
/// in C major and in G major, that read one G major chord hypothesis.
fn shared_chord_exits() -> Vec<usize> {
    let g_major = reading("G").chord;
    let in_g = Function::diatonic(Key::new(tpc_from_name("G").unwrap(), Mode::Major));
    let none = KeyHypothesisId::NONE;
    let mut layers = Layers {
        chord: chord_layer_of(&[chord_segment(g_major)], &[ChordHypothesisId::NONE]),
        key: key_layer_of(&[ChordHypothesisId::new(0); 2], &[reading("G").function, in_g], &[none; 2]),
        ..Layers::default()
    };
    let slices = vec![slice_of(0.0, &[]); 2];
    layers.remember(&slices);
    let moment = Moment { slices: &slices, index: 1, layers: &layers };
    let exits = Exits::of(&moment, &[KeyHypothesisId::new(0), KeyHypothesisId::new(1)], &[], &rules(false));
    exits.keys.iter().map(|exit| exit.chord_exit).collect()
}

#[test]
fn key_hypotheses_that_read_one_chord_hypothesis_share_its_exit() {
    assert_eq!(shared_chord_exits(), [0, 0]);
}
