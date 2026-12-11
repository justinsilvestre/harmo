//! Rules about the raised fourth degree as evidence that the music has moved to the dominant key.

use crate::engine::key::contexts::{KeyCloseContext, KeyTransitionContext};
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::Reading;
use crate::engine::provisional::{Provisional, share_param};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;

pub const RULES: &[Rule] = &[Rule {
    id: "key.raised_fourth",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer not to hear a dominant triad moving to its tonic as V–I of a key whose fourth \
              degree was last heard raised. The raised fourth degree is the leading tone of the \
              dominant key, so after it the same two chords are better heard as I–IV in that key, \
              as when G and C follow an F♯ in C major. The charge is counted as the tonic arrives \
              and withdrawn when the key's own fourth degree sounds within two quarter notes of the \
              tonic's arrival, which shows the old key still in force: the tonic's segment settles it \
              as it closes, by whether the fourth degree sounded in it within that time. A dominant seventh is not charged, since its seventh is the \
              fourth degree itself.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (the consistent use of accidentals that distinguish the second key from the first as evidence of a modulation)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 304 (the point of modulation is often a chord with an accidental not found in the first key; F♯° functions more naturally in G than in C, and the C chord before it is I in C and IV in G)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.5,
    params: &[WAIVER_TIME, PROVISIONAL_SHARE],
    hooks: &[Hook::Key(KeyHook::Transition(raised_fourth)), Hook::Key(KeyHook::Close(fourth_heard_after))],
}];

/// How soon after the tonic's arrival the key's own fourth degree must sound to repay the charge.
const WAIVER_TIME: Param = Param {
    index: 0,
    name: "waiver_time",
    default: 2.0,
    unit: "quarter notes",
    provenance: "chosen: 7e35101, round 6, as a look-ahead within the two quarter notes the listener could then hear ahead; measured: 7e35101, round 6 (no waiver: tune full +0.09 against +0.11 at weight 0.5); measured: sweeps/round7-constants.json, round 7 (0 / 1: tune full -0.01 / -0.00; kept)",
};

/// The share of the charge counted as the tonic arrives, before the music after it is heard.
const PROVISIONAL_SHARE: Param = share_param(
    1,
    1.0,
    "chosen: the whole charge, as the rule counted it before memory step 5; not yet measured",
);

/// What a V–I heard after a raised fourth degree costs.
const AFTER_RAISED: f32 = -1.0;

const EPSILON: f64 = 1e-6;

fn raised_fourth(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    if !is_dominant_triad_to_tonic(&previous.reading(), context.next) {
        return 0.0;
    }
    let slices = context.history.slices;
    let opening = slices.partition_point(|s| s.start < context.slice.start - EPSILON);
    if !is_charged(&previous.reading(), context.next, &slices[..opening]) {
        return 0.0;
    }
    Provisional::from_param(&PROVISIONAL_SHARE, params).counted(AFTER_RAISED)
}

/// Settles the charge when the segment is a charged tonic: the key's own fourth degree sounding in it
/// soon after the tonic's arrival withdraws it, and otherwise the rest is charged.
fn fourth_heard_after(context: &KeyCloseContext, params: &[f64]) -> f32 {
    let (segment, slices) = (context.segment, context.history.slices);
    if segment.function.tonicized.is_some() || segment.heard.chord.root != segment.function.key.tonic {
        return 0.0;
    }
    let Some(previous) = context.history.earlier().segments().next() else { return 0.0 };
    let opening = segment.heard.start as usize;
    if !is_charged(&previous.reading(), &segment.reading(), &slices[..opening]) {
        return 0.0;
    }
    let fourth = segment.function.key.tonic - 1;
    let horizon = slices[opening].start + WAIVER_TIME.read(params) - EPSILON;
    let soon = context.slices.iter().take_while(|s| s.start < horizon);
    let withdrawn = if soon.into_iter().any(|s| sounds(s, fourth)) { 1.0 } else { 0.0 };
    Provisional::from_param(&PROVISIONAL_SHARE, params).settled(AFTER_RAISED, withdrawn)
}

/// Reports whether moving from the reading to the next, after the given slices, is charged:
/// a dominant triad moving to its tonic, after the key's fourth degree was last heard raised.
pub fn is_charged(dominant: &Reading, next: &Reading, before: &[Slice]) -> bool {
    is_dominant_triad_to_tonic(dominant, next) && was_last_raised(before, dominant.function.key.tonic - 1)
}

/// Reports whether a reading is the major dominant triad of its key and the next is that key's tonic.
fn is_dominant_triad_to_tonic(dominant: &Reading, next: &Reading) -> bool {
    let key = dominant.function.key;
    let is_dominant = dominant.function.tonicized.is_none()
        && dominant.chord.root == key.tonic + 1
        && dominant.chord.quality == Quality::Major;
    is_dominant
        && next.function.key == key
        && next.function.tonicized.is_none()
        && next.chord.root == key.tonic
}

/// Reports whether, of a fourth degree and its raised form, the raised form sounded last.
fn was_last_raised(slices: &[Slice], fourth: Tpc) -> bool {
    let raised = fourth + 7;
    let last = slices.iter().rev().find(|s| sounds(s, fourth) || sounds(s, raised));
    last.is_some_and(|s| sounds(s, raised) && !sounds(s, fourth))
}

fn sounds(slice: &Slice, tpc: Tpc) -> bool {
    slice.notes.iter().any(|note| note.tpc == tpc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::key::contexts::KeyHistory;
    use crate::engine::model::Function;
    use crate::engine::model::{ChordSegment, KeySegment};
    use crate::engine::test_layers::{history_after, key_segment, path_of};
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::Chord;
    use crate::theory::key::{Key, Mode};

    fn tpc(name: &str) -> i32 {
        tpc_from_name(name).unwrap()
    }

    fn reading(root: &str, quality: Quality) -> Reading {
        let key = Key::new(tpc("C"), Mode::Major);
        Reading { chord: Chord::new(tpc(root), quality), function: Function::diatonic(key) }
    }

    /// A one-beat slice starting at `start` that sounds the named pitches.
    fn slice(start: f64, names: &[&str]) -> Slice {
        let note = |name: &&str| SliceNote {
            tpc: tpc(name),
            midi: 60,
            attacked: true,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: 2,
        };
        let notes = names.iter().map(note).collect();
        Slice {
            start,
            duration: 1.0,
            notes,
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Scores a move from the given dominant reading, over the slices before the tonic,
    /// to C major arriving on a slice with the given pitches, followed by one more slice.
    fn score(dominant: Quality, before: &[&[&str]], tonic: &[&str], after: &[&str]) -> f32 {
        let mut slices: Vec<Slice> =
            before.iter().enumerate().map(|(i, names)| slice(i as f64, names)).collect();
        let opening = slices.len();
        slices.push(slice(opening as f64, tonic));
        slices.push(slice(opening as f64 + 1.0, after));
        let previous = key_segment(reading("G", dominant));
        let next = reading("C", Quality::Major);
        let history = KeyHistory::empty(&slices);
        raised_fourth(
            &KeyTransitionContext::new(Some(&previous), &next, &slices[opening], history),
            &RULES[0].default_params(),
        )
    }

    #[test]
    fn a_dominant_after_the_raised_fourth_is_charged() {
        assert_eq!(
            score(Quality::Major, &[&["D", "F#", "A"], &["G", "B", "D"]], &["C", "E", "G"], &["C"]),
            -1.0
        );
    }

    #[test]
    fn a_dominant_after_the_fourth_degree_is_not_charged() {
        assert_eq!(score(Quality::Major, &[&["F#"], &["F", "G", "B"]], &["C", "E", "G"], &["C"]), 0.0);
    }

    #[test]
    fn the_charge_comes_before_the_fourth_degree_is_heard() {
        assert_eq!(
            score(Quality::Major, &[&["D", "F#", "A"], &["G", "B", "D"]], &["C", "E", "G"], &["F"]),
            -1.0
        );
    }

    /// Scores the close of a C major segment that follows a G major segment over the slices before it,
    /// opening on a slice with the given pitches and holding one more.
    fn repaid(before: &[&[&str]], tonic: &[&str], after: &[&str]) -> f32 {
        let mut slices: Vec<Slice> =
            before.iter().enumerate().map(|(i, names)| slice(i as f64, names)).collect();
        let opening = slices.len();
        slices.push(slice(opening as f64, tonic));
        slices.push(slice(opening as f64 + 1.0, after));
        let dominant = key_segment(reading("G", Quality::Major));
        let tonic_segment = KeySegment {
            heard: ChordSegment { start: opening as u32, ..key_segment(reading("C", Quality::Major)).heard },
            ..key_segment(reading("C", Quality::Major))
        };
        let path = path_of(&[dominant, tonic_segment]);
        let history = history_after(&path, &slices);
        let context = KeyCloseContext {
            segment: &tonic_segment,
            slices: &slices[opening..],
            next_slice: None,
            history,
        };
        fourth_heard_after(&context, &RULES[0].default_params())
    }

    #[test]
    fn the_fourth_degree_heard_right_after_the_tonic_repays_the_charge() {
        assert_eq!(repaid(&[&["D", "F#", "A"], &["G", "B", "D"]], &["C", "E", "G"], &["F"]), 1.0);
    }

    #[test]
    fn a_tonic_without_its_fourth_degree_repays_nothing() {
        assert_eq!(repaid(&[&["D", "F#", "A"], &["G", "B", "D"]], &["C", "E", "G"], &["C"]), 0.0);
    }

    #[test]
    fn a_dominant_seventh_is_not_charged() {
        assert_eq!(
            score(Quality::DominantSeventh, &[&["D", "F#", "A"], &["G", "B", "D"]], &["C", "E", "G"], &["C"]),
            0.0
        );
    }

    #[test]
    fn a_dominant_with_neither_form_of_the_fourth_heard_is_not_charged() {
        assert_eq!(score(Quality::Major, &[&["G", "B", "D"]], &["C", "E", "G"], &["C"]), 0.0);
    }
}
