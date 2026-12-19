mod audit;
mod exits;

use harmo::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use harmo::engine::key::hooks::KeyHook;
use harmo::engine::layers::Layers;
use harmo::engine::model::ChordHypothesisId;
use harmo::engine::model::{
    ChordHypothesis, ChordSegment, Function, KeyHypothesis, KeyHypothesisId, Reading,
};
use harmo::engine::moment::Moment;
use harmo::engine::rule::{Hook, Rule, Topic};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::pending::{Pending, PendingChordHypothesisId, PendingKeyHypothesis};
use harmo::engine::search::step::Search;
use harmo::engine::search::*;
use harmo::engine::test_layers::{i_v_i, key_segment, layers_of, slice_of};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use timing::Stopwatch;

fn in_c(root: &str, quality: Quality) -> Reading {
    let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
    Reading { chord: Chord::new(tpc_from_name(root).unwrap(), quality), function: Function::diatonic(key) }
}

/// Analyzes I–V–I in C major, with the given rule weights.
fn analyze_i_v_i(overrides: &[(&str, f32)]) -> Analysis {
    let weights = overrides.iter().map(|(id, weight)| (id.to_string(), *weight)).collect();
    let rules = RuleSet::new(harmo::rules::default_rules(), &weights).unwrap();
    analyze(&i_v_i(), &rules, &Config::default())
}

/// The ids of the default rules of the key layer that score, so that they can be switched off.
fn key_scoring_rules() -> Vec<(&'static str, f32)> {
    let scores = |rule: &&Rule| {
        use KeyHook::{Close, Departure, RivalCandidate, Slice, Transition};
        rule.hooks.iter().any(|hook| {
            matches!(hook, Hook::Key(Slice(_) | Transition(_) | Departure(_) | Close(_) | RivalCandidate(_)))
        })
    };
    harmo::rules::default_rules().iter().filter(scores).map(|rule| (rule.id, 0.0)).collect()
}

#[test]
fn without_key_scores_a_key_hypothesis_scores_nothing_of_its_own() {
    let layers = analyze_i_v_i(&key_scoring_rules()).layers;
    assert!(layers.key.hypotheses.iter().all(|h| h.score == 0.0));
}

/// Returns the chord hypothesis that a key hypothesis reads, or `ChordHypothesisId::NONE` for none.
fn chord_hypothesis_read(layers: &Layers, hypothesis: KeyHypothesisId) -> ChordHypothesisId {
    if hypothesis == KeyHypothesisId::NONE {
        return ChordHypothesisId::NONE;
    }
    layers.key.get(hypothesis).reads
}

/// Reports whether, for every key hypothesis, the chord hypothesis it reads links to the chord hypothesis
/// that its own link of the given kind reads.
fn links_agree(
    link: fn(&KeyHypothesis) -> KeyHypothesisId,
    chord_link: fn(&ChordHypothesis) -> ChordHypothesisId,
) -> bool {
    let layers = analyze_i_v_i(&[]).layers;
    let agrees =
        |h: &KeyHypothesis| chord_link(layers.chord.get(h.reads)) == chord_hypothesis_read(&layers, link(h));
    layers.key.hypotheses.iter().all(agrees)
}

#[test]
fn a_chord_hypothesis_extends_the_chord_hypothesis_of_its_key_hypothesis_s_parent() {
    assert!(links_agree(|h| h.parent, |c| c.parent));
}

#[test]
fn a_chord_hypothesis_follows_the_chord_hypothesis_of_its_key_hypothesis_s_previous_segment() {
    assert!(links_agree(|h| h.previous, |c| c.previous));
}

#[test]
fn the_chord_path_of_a_final_hypothesis_holds_the_chords_of_its_key_path() {
    let analysis = analyze_i_v_i(&[]);
    let layers = &analysis.layers;
    let chords_of = |hypothesis: KeyHypothesisId| {
        let along_keys = layers.key.path_back(hypothesis).map(|h| layers.chord_hypothesis_of(h).unit);
        let chord_hypothesis = layers.key.get(hypothesis).reads;
        let along_chords = layers.chord.path_back(chord_hypothesis).map(|c| layers.chord.get(c).unit);
        let starts =
            |segments: Vec<ChordSegment>| segments.iter().map(|s| (s.start, s.chord)).collect::<Vec<_>>();
        starts(along_keys.collect()) == starts(along_chords.collect())
    };
    assert!(analysis.settled.iter().all(|&(hypothesis, _)| chords_of(hypothesis)));
}

/// Puts every segment in one rival group, as a member named by its chord.
fn same_group(context: &ChordRivalContext, _: &[f64]) -> Option<Rival> {
    let chord = context.segment.chord;
    Some(Rival {
        group: 0,
        member: (chord.root as u64) << 8 | chord.quality as u64,
        cost: 0.0,
        kind: RivalKind::Reading,
    })
}

/// The default rules, with a rival hook that puts every segment in the same group if `rival_hook`.
fn rules_with(rival_hook: bool) -> RuleSet {
    let rival = Rule {
        id: "test.rival",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 1.0,
        params: &[],
        hooks: &[Hook::Chord(ChordHook::Rival(same_group))],
    };
    let rules = harmo::rules::default_rules().into_iter().chain(rival_hook.then_some(rival));
    RuleSet::new(rules.collect(), &Default::default()).unwrap()
}

/// Proposes the hypotheses of a C major slice after a beam that holds the given readings
/// of the slice before, best first.
fn step_after(readings: &[Reading], rules: &RuleSet) -> Pending {
    let previous = vec![KeyHypothesisId::NONE; readings.len()];
    let mut layers = layers_of(&readings.iter().map(|&r| key_segment(r)).collect::<Vec<_>>(), &previous);
    for (i, hypothesis) in layers.key.hypotheses.iter_mut().enumerate() {
        hypothesis.score = -(i as f32);
    }
    let slices = [
        slice_of(0.0, &[("G", 43), ("B", 62), ("D", 67)]),
        slice_of(1.0, &[("C", 48), ("E", 64), ("G", 67)]),
    ];
    layers.pitch = harmo::engine::test_layers::pitch_of(&slices);
    let beam: Vec<KeyHypothesisId> = (0..readings.len() as u32).map(KeyHypothesisId::new).collect();
    let config = Config::default();
    let stopwatch = Stopwatch::start();
    let mut search = Search { rules, config: &config, stopwatch, audit: None };
    search.step(&Moment { slices: &slices, index: 1, layers: &layers }, (&beam, &[]))
}

/// Returns the pending chord hypothesis of each hypothesis that opens a C major chord after `parent`.
fn c_major_chord_hypotheses(pending: &Pending, parent: KeyHypothesisId) -> Vec<PendingChordHypothesisId> {
    let c_major = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
    let opens_c = |h: &&PendingKeyHypothesis| {
        h.parent == parent && h.previous == parent && pending.chord.get(h.reads).unit.chord == c_major
    };
    pending.key.hypotheses.iter().filter(opens_c).map(|h| h.reads).collect()
}

#[test]
fn readings_of_one_chord_after_one_chord_hypothesis_share_a_chord_hypothesis() {
    let pending = step_after(&[in_c("G", Quality::Major)], &rules_with(false));
    let chord_hypotheses = c_major_chord_hypotheses(&pending, KeyHypothesisId::new(0));
    assert!(chord_hypotheses.len() > 1 && chord_hypotheses.iter().all(|&h| h == chord_hypotheses[0]));
}
