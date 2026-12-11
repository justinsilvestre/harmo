//! Scores chord changes in a single melodic line by the harmony that the line's notes imply.

use crate::engine::chord::hooks::{ChordCloseContext, ChordHook, ChordTransitionContext};
use crate::engine::provisional::{Provisional, share_param};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

pub const RULES: &[Rule] = &[Rule {
    id: "chord.implied_harmony",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Where a single line sounds alone (one pitch class, in unison or octaves), keep the \
              harmony already heard unless the line's notes over the next two quarter notes fit the \
              new chord better than the old. A new segment, even one restating the same chord, is \
              charged a provisional share of 1 as it opens on the line, since the line that would \
              bear it out has not yet been heard. Once the segment closes, the share of the line's \
              sounding time, over its first two quarter notes, by which the new chord's tones exceed \
              the old chord's withdraws that share of the cost, and the rest is charged.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 159–160 (an unaccompanied melody implies harmonies that it does not fully \
                      state; the notes of a line fit several chords, so context decides)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 189 (an arpeggiation moves between two tones of the same chord)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 213 (the harmonies implied by an unaccompanied melodic line)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.25,
    params: &[SPAN, PROVISIONAL_SHARE],
    hooks: &[
        Hook::Chord(ChordHook::Transition(implied_harmony)),
        Hook::Chord(ChordHook::Close(line_support)),
    ],
}];

/// How much of the line, from the change, is read.
const SPAN: Param = Param {
    index: 0,
    name: "span",
    default: 2.0,
    unit: "quarter notes",
    provenance: "measured: r7-monody, round 7, as a look-ahead, on a first form of the rule at weight 0.5 (1 / 1.5 / 2 quarter notes: tune full +0.12 / +0.14 / +0.16 against round7-base2; 2 was the most the listener could then look ahead)",
};

/// The share of the cost charged as the segment opens, before the line is heard.
const PROVISIONAL_SHARE: Param = share_param(
    1,
    1.0,
    "chosen: the whole cost, as the rule charged it before memory step 5; not yet measured",
);

/// What a change on a single line that the line does not bear out costs.
const UNSUPPORTED: f32 = -1.0;

const EPSILON: f64 = 1e-6;

/// Charges a new segment that opens on a single line its provisional share, until the line is heard.
fn implied_harmony(context: &ChordTransitionContext, params: &[f64]) -> f32 {
    if context.previous.is_none() || !context.slice.is_single_line() {
        return 0.0;
    }
    Provisional::from_param(&PROVISIONAL_SHARE, params).counted(UNSUPPORTED)
}

/// Settles the charge on a segment that opened on a single line once the segment closes:
/// the share of the line's sounding time, over its first quarter notes, by which its chord's tones
/// exceed the chord before it, withdraws that share of the cost.
fn line_support(context: &ChordCloseContext, params: &[f64]) -> f32 {
    let Some(opening) = context.slices.first().filter(|s| s.is_single_line()) else { return 0.0 };
    let Some(previous) = context.history.segments().nth(1) else { return 0.0 };
    let line = line_from(context.slices, opening.start + SPAN.read(params));
    let support = line_fit(line.clone(), context.segment.chord) - line_fit(line, previous.chord);
    let withdrawn = support.clamp(0.0, 1.0) as f32;
    Provisional::from_param(&PROVISIONAL_SHARE, params).settled(UNSUPPORTED, withdrawn)
}

/// Returns the slices of the single line that sounds without interruption from the first slice
/// until `end`, each with the time it sounds before then.
fn line_from<'a>(slices: &'a [Slice], end: f64) -> impl Iterator<Item = (&'a Slice, f64)> + Clone {
    let sounds_in_span = move |s: &&Slice| s.start < end - EPSILON && s.is_single_line();
    let timed = move |s: &'a Slice| (s, (s.start + s.duration).min(end) - s.start);
    slices.iter().take_while(sounds_in_span).map(timed)
}

/// Returns the share of the line's sounding time taken by tones of the chord.
fn line_fit<'a>(line: impl Iterator<Item = (&'a Slice, f64)>, chord: Chord) -> f64 {
    let (mut fit, mut total) = (0.0, 0.0);
    for (slice, time) in line {
        total += time;
        if chord.member_index_enharmonic(slice.notes[0].tpc).is_some() {
            fit += time;
        }
    }
    if total > 0.0 { fit / total } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::chord::hooks::ChordHistory;
    use crate::engine::model::ChordHypothesisId;
    use crate::engine::model::ChordSegment;
    use crate::engine::model::{Function, Reading};
    use crate::engine::test_layers::{chord_segment, key_segment, path_of};
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::Quality;
    use crate::theory::key::{Key, Mode};

    /// The major triad on a root.
    fn major(root: &str) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), Quality::Major)
    }

    /// Returns one slice per beat, each sounding the named notes.
    fn slices(beats: &[&[&str]]) -> Vec<Slice> {
        let note = |name: &&str| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 60,
            attacked: true,
            onset_level: 2,
            part: 0,
            voice: 1,
            melody: false,
        };
        let slice = |(i, names): (usize, &&[&str])| Slice {
            start: i as f64,
            duration: 1.0,
            notes: names.iter().map(note).collect(),
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        beats.iter().enumerate().map(slice).collect()
    }

    /// Scores a change from C major to G major on the second of the given beats,
    /// charged as it opens and repaid as a segment holding the rest of the beats closes.
    fn change_from_c_to_g(beats: &[&[&str]]) -> f32 {
        let slices = slices(beats);
        let previous = ChordSegment { members_heard: 0b111, ..chord_segment(major("C")) };
        let context = ChordTransitionContext {
            previous: Some(&previous),
            next: major("G"),
            slice: &slices[1],
            history: ChordHistory::empty(&slices),
        };
        let params = RULES[0].default_params();
        let charge = implied_harmony(&context, &params);
        let segment = ChordSegment { start: 1, ..chord_segment(major("G")) };
        let in_c = |chord| {
            key_segment(Reading {
                chord,
                function: Function::diatonic(Key::new(tpc_from_name("C").unwrap(), Mode::Major)),
            })
        };
        let path = path_of(&[in_c(major("C")), in_c(major("G"))]);
        let history = ChordHistory::new(&path, &slices, ChordHypothesisId::new(1));
        let close = ChordCloseContext { segment: &segment, slices: &slices[1..], next_slice: None, history };
        charge + line_support(&close, &params)
    }

    #[test]
    fn a_change_on_a_line_is_charged_in_full_as_it_opens() {
        let slices = slices(&[&["C", "E"], &["B"]]);
        let previous = chord_segment(major("C"));
        let context = ChordTransitionContext {
            previous: Some(&previous),
            next: major("G"),
            slice: &slices[1],
            history: ChordHistory::empty(&slices),
        };
        assert_eq!(implied_harmony(&context, &RULES[0].default_params()), -1.0);
    }

    #[test]
    fn a_change_the_line_outlines_costs_nothing() {
        assert_eq!(change_from_c_to_g(&[&["C", "E"], &["B"], &["D"], &["F"]]), 0.0);
    }

    #[test]
    fn a_change_the_line_fits_no_better_costs_the_most() {
        assert_eq!(change_from_c_to_g(&[&["C", "E"], &["G"], &["F"], &["A"]]), -1.0);
    }

    #[test]
    fn a_change_the_line_partly_supports_costs_part() {
        assert_eq!(change_from_c_to_g(&[&["C", "E"], &["B"], &["A"], &["C"]]), -0.5);
    }

    #[test]
    fn a_change_on_a_chord_costs_nothing() {
        assert_eq!(change_from_c_to_g(&[&["C", "E"], &["G", "B"], &["F"], &["A"]]), 0.0);
    }
}
