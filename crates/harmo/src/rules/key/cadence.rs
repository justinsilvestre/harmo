//! Rules about cadences as evidence for a key.

use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::KeySegment;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024};
use crate::theory::chord::Quality;

pub const RULES: &[Rule] = &[Rule {
    id: "key.cadential_confirmation",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer keys confirmed by a perfect authentic cadence: a root-position V or V7 followed by \
              a root-position I on a strong beat. A cadence in a new key is what confirms a modulation, \
              while the same chords heard as applied chords of the old key earn nothing here.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the role of a cadential progression is to confirm a tonal center)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 588 (a modulation's new tonic is confirmed as such by cadential function)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a modulation is, most importantly, confirmed with a cadence)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.375,
    params: &[STRONG_BEAT, PERFECT, PREPARED],
    hooks: &[Hook::Key(KeyHook::Transition(cadential_confirmation))],
}];

/// The weakest metric level on which a cadential tonic may arrive (3 = mid-measure in duple meters).
const STRONG_BEAT: Param = Param {
    index: 0,
    name: "strong_beat",
    default: 3.0,
    unit: "metric level",
    provenance: "chosen: 15273b4, round 2 (Kostka, Payne and Almen 2023, p. 149: the last chord of a cadence usually falls on a stronger beat than the one before it, but no level is given); measured: sweeps/round7-constants.json, round 7 (2 / 4: tune full -0.05 / -0.08; kept)",
};

/// Round 11 trial, off by default: when 1, the tonic must arrive with the tonic in the top voice.
const PERFECT: Param = Param {
    index: 1,
    name: "perfect",
    default: 0.0,
    unit: "switch",
    provenance: "trial: round 11, branch r11-evidence (a perfect authentic cadence has the tonic in the soprano; Caplin 2024; Kostka, Payne and Almen 2023, p. 146)",
};

/// Round 11 trial, off by default: when 1, the dominant must follow a predominant (ii, IV, their
/// inversions, or an augmented sixth) or a cadential six-four, as in a full cadential progression.
const PREPARED: Param = Param {
    index: 2,
    name: "prepared",
    default: 0.0,
    unit: "switch",
    provenance: "trial: round 11, branch r11-evidence (the cadential progression: tonic, predominant, dominant, tonic; Caplin 2024; Kostka, Payne and Almen 2023, p. 146)",
};

fn cadential_confirmation(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let confirms = is_cadence(context, params);
    let perfect = PERFECT.read(params) < 0.5 || is_soprano_tonic(context);
    let prepared = PREPARED.read(params) < 0.5 || is_prepared(context);
    if confirms && perfect && prepared { 1.0 } else { 0.0 }
}

fn is_soprano_tonic(context: &KeyTransitionContext) -> bool {
    let soprano = context.slice.notes.iter().max_by_key(|note| note.midi).map(|note| note.tpc);
    soprano == Some(context.next.function.key.tonic)
}

/// Reports whether the segment before the dominant is a predominant or a cadential six-four in the key.
fn is_prepared(context: &KeyTransitionContext) -> bool {
    let key = context.next.function.key;
    let Some(before) = context.history.segments().nth(1) else { return false };
    if before.function.key != key || before.function.tonicized.is_some() {
        return false;
    }
    let root = before.heard.chord.root;
    let is_six_four = root == key.tonic && before.heard.bass_tpc() == key.tonic + 1;
    let is_predominant = root == key.tonic + 2 || root == key.tonic - 1;
    let is_augmented_sixth = matches!(
        before.heard.chord.quality,
        Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth
    );
    is_six_four || is_predominant || is_augmented_sixth
}

fn is_cadence(context: &KeyTransitionContext, params: &[f64]) -> bool {
    let Some(previous) = context.previous else { return false };
    let tonic = context.next;
    let key = tonic.function.key;
    let is_tonic =
        tonic.function.tonicized.is_none() && tonic.chord.root == key.tonic && previous.function.key == key;
    let bass_is_tonic = context.slice.bass().is_some_and(|note| note.tpc == key.tonic);
    let is_strong = f64::from(context.slice.metric_level) >= STRONG_BEAT.read(params);
    is_tonic && bass_is_tonic && is_strong && is_root_position_dominant(previous)
}

fn is_root_position_dominant(segment: &KeySegment) -> bool {
    let (chord, function) = (segment.heard.chord, segment.function);
    let is_dominant = function.tonicized.is_none()
        && chord.root == function.key.tonic + 1
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    is_dominant && segment.heard.bass_tpc() == chord.root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bass::Bass;
    use crate::engine::key::contexts::KeyHistory;
    use crate::engine::model::{ChordSegment, Function, KeySegment, Reading};
    use crate::engine::test_layers::key_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::{Slice, SliceNote};
    use crate::theory::chord::Chord;
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> i32 {
        tpc_from_name(name).unwrap()
    }

    fn reading(root: &str, quality: Quality) -> Reading {
        let key = Key::new(tpc("C"), Mode::Major);
        Reading { chord: Chord::new(tpc(root), quality), function: Function::diatonic(key) }
    }

    /// Scores G7, with the given bass, moving to C major on a slice with the given bass and metric level.
    fn cadence(dominant_bass: &str, tonic_bass: &str, metric_level: u8) -> f32 {
        let bass = Bass { note: Some((43, tpc(dominant_bass))), ..Bass::default() };
        let dominant = reading("G", Quality::DominantSeventh);
        let segment = key_segment(dominant);
        let previous = KeySegment { heard: ChordSegment { bass, ..segment.heard }, ..segment };
        let note = SliceNote {
            tpc: tpc(tonic_bass),
            midi: 48,
            attacked: true,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: metric_level,
        };
        let slice = Slice {
            start: 1.0,
            duration: 1.0,
            notes: vec![note],
            measure: 0,
            metric_level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        let next = reading("C", Quality::Major);
        let history = KeyHistory::empty(&[]);
        let params = RULES[0].default_params();
        cadential_confirmation(&KeyTransitionContext::new(Some(&previous), &next, &slice, history), &params)
    }

    #[test]
    fn root_position_cadence_on_a_downbeat_confirms_the_key() {
        assert_eq!(cadence("G", "C", 4), 1.0);
    }

    #[test]
    fn inverted_dominant_does_not_confirm_the_key() {
        assert_eq!(cadence("B", "C", 4), 0.0);
    }

    #[test]
    fn inverted_tonic_does_not_confirm_the_key() {
        assert_eq!(cadence("G", "E", 4), 0.0);
    }

    #[test]
    fn tonic_on_a_weak_beat_does_not_confirm_the_key() {
        assert_eq!(cadence("G", "C", 2), 0.0);
    }
}
