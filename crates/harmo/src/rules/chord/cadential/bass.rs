//! The rule that hears a cadential six-four where the bass of a triad moves to its fifth.

use crate::engine::chord::hooks::{ChordCloseContext, ChordHook};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::pitch_class;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};

pub(crate) const CADENTIAL_SIX_FOUR: Citation = Citation {
    source: KOSTKA_PAYNE_ALMEN_2023,
    locator: "p. 135 (the cadential I64 does not represent a tonic triad, and some label it as the V it \
              delays, V 6/4–5/3)",
};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.cadential_bass",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Charge a triad in root position or first inversion whose bass moves to its fifth on a beat \
              and stays there until a new chord over the same bass drops the triad's root, \
              where the fifth arrives on a beat at least as strong as the new chord's. \
              The fifth is then the bass of a cadential six-four, which delays the dominant on that bass \
              and does not prolong the triad heard before it, so it is read as a segment of its own.",
    citations: &[
        CADENTIAL_SIX_FOUR,
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential I64 is not a tonic triad: I–ii–I64–V–I is not I–ii–I–V–I; \
                      it falls on a stronger beat than the V, and its root and third move down by step \
                      over the held bass)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "pp. 224, 231 (the cadential six-four embellishes a root-position V over the same bass \
                      and falls on a stronger beat than the V it resolves to)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "pp. 23, 59 (the cadential six-four embellishes the dominant proper; \
                      its six-four intervals over the bass act as suspensions)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[BEAT_LEVEL],
    hooks: &[Hook::Chord(ChordHook::Close(cadential_bass))],
}];

/// The weakest metric level on which the fifth's arrival in the bass counts (2 = any beat).
const BEAT_LEVEL: Param = Param {
    index: 0,
    name: "beat_level",
    default: 2.0,
    unit: "metric level",
    provenance: "chosen: round 24, as chord.bass_change's beat level (Kostka, Payne and Almén 2023, p. 135: \
                 the six-four falls on a stronger beat than the V, or a stronger part of the beat)",
};

/// Returns -1 when the segment ends with its fifth in the bass as a cadential six-four, and 0 otherwise.
fn cadential_bass(context: &ChordCloseContext, params: &[f64]) -> f32 {
    let chord = context.segment.chord;
    let Some(&[root, _, fifth]) = triad_pitches(chord).as_deref() else { return 0.0 };
    let bass_is_fifth = context.segment.bass.note.is_some_and(|(_, tpc)| pitch_class(tpc) == fifth);
    let Some(next) = context.next_slice.filter(|_| !bass_is_fifth) else { return 0.0 };
    let Some(arrival) = fifth_arrival(context.slices, root, fifth) else { return 0.0 };
    let is_accented = arrival.metric_level >= (BEAT_LEVEL.read(params) as u8).max(next.metric_level);
    let resolves = has_bass(next, fifth) && !sounds(next, root);
    if is_accented && resolves { -1.0 } else { 0.0 }
}

/// Returns the pitch classes of a major or minor triad's root, third and fifth.
fn triad_pitches(chord: Chord) -> Option<Vec<u8>> {
    let is_triad = matches!(chord.quality, Quality::Major | Quality::Minor);
    is_triad.then(|| chord.members().map(pitch_class).collect())
}

/// Returns the slice where `fifth` is first struck at its lowest in the bass,
/// within the slices at the segment's end over which the fifth stays the bass,
/// when another pitch class was the bass before them and the root sounds over them.
fn fifth_arrival(slices: &[Slice], root: u8, fifth: u8) -> Option<&Slice> {
    let held = slices.iter().rev().take_while(|s| s.notes.is_empty() || has_bass(s, fifth)).count();
    let (before, tail) = slices.split_at(slices.len() - held);
    let had_other_bass =
        before.iter().rev().find(|s| !s.notes.is_empty()).is_some_and(|s| !has_bass(s, fifth));
    let has_root_over = tail.iter().any(|s| sounds(s, root));
    let lowest = |s: &&Slice| s.bass().map_or(i32::MAX, |n| n.midi);
    let arrival = tail.iter().min_by_key(lowest);
    arrival.filter(|_| had_other_bass && has_root_over)
}

fn has_bass(slice: &Slice, pitch: u8) -> bool {
    slice.bass().is_some_and(|n| pitch_class(n.tpc) == pitch)
}

fn sounds(slice: &Slice, pitch: u8) -> bool {
    slice.notes.iter().any(|n| pitch_class(n.tpc) == pitch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::bass::Bass;
    use crate::engine::chord::hooks::ChordHistory;
    use crate::engine::model::ChordSegment;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    fn slice(notes: &[(i32, &str)], metric_level: u8) -> Slice {
        let note = |&(midi, name): &(i32, &str)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked: true,
            onset_level: metric_level,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: notes.iter().map(note).collect(),
            measure: 0,
            metric_level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Scores a C major segment in root position over C3, then a six-four over G2 at `six_four_level`,
    /// closed before `next`.
    fn score(six_four_level: u8, next: &Slice) -> f32 {
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        let bass = Bass { note: Some((48, tpc_from_name("C").unwrap())), ..Bass::default() };
        let segment = ChordSegment { members_heard: 0b111, bass, ..chord_segment(chord) };
        let root_position = slice(&[(48, "C"), (64, "E"), (67, "G")], 4);
        let slices = [root_position, slice(&[(43, "G"), (60, "C"), (64, "E")], six_four_level)];
        let history = ChordHistory::empty(&[]);
        let context =
            ChordCloseContext { segment: &segment, slices: &slices, next_slice: Some(next), history };
        cadential_bass(&context, &RULES[0].default_params())
    }

    fn dominant(metric_level: u8) -> Slice {
        slice(&[(43, "G"), (59, "B"), (62, "D")], metric_level)
    }

    #[test]
    fn a_fifth_held_into_the_dominant_on_a_weaker_beat_is_charged() {
        assert_eq!(score(4, &dominant(2)), -1.0);
    }

    #[test]
    fn a_fifth_on_a_weaker_beat_than_the_dominant_is_not_charged() {
        assert_eq!(score(2, &dominant(4)), 0.0);
    }

    #[test]
    fn a_fifth_that_leaves_the_bass_is_not_charged() {
        assert_eq!(score(4, &slice(&[(41, "F"), (57, "A"), (60, "C")], 2)), 0.0);
    }

    #[test]
    fn a_fifth_under_the_root_again_is_not_charged() {
        assert_eq!(score(4, &slice(&[(43, "G"), (60, "C"), (65, "F")], 2)), 0.0);
    }
}
