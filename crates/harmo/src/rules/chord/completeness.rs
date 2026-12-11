//! Rules about which chord members a segment must contain.

use crate::engine::chord::hooks::{ChordCloseContext, ChordHook};
use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018};
use crate::score::slicing::{Slice, SliceNote};

pub const RULES: &[Rule] = &[
    Rule {
        id: "chord.completeness",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Prefer segments in which the root and third are heard. The fifth is often omitted; \
              the root and third rarely are.",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 82 (complete and incomplete triads in root position)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "pp. 121–122 (incomplete triads in first inversion)",
            },
        ],
        principles: &[],
        explainers: &[],
        default_weight: 1.5,
        params: &[MISSING_THIRD],
        hooks: &[Hook::Chord(ChordHook::Close(completeness))],
    },
    Rule {
        id: "chord.seventh_evidence",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Read a seventh chord only when the seventh sounds for a substantial share of the span \
                  (half or more costs nothing; a passing seventh is better read as a nonchord tone), \
                  or when it is struck together with the root, as part of the sonority rather than \
                  a melodic figure. A brief seventh approached or left by leap, as in an arpeggiated \
                  chord, costs half as much, since it fits neither the suspension nor the passing figure.",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 247 (a 7th approached as a passing tone may be an NCT; relative duration decides)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 219 (the 7th originated as a downward-resolving suspension or descending passing tone)",
            },
            Citation {
                source: SCHULTZ_ET_AL_2018,
                locator: "pp. 68–69 (a nonchord tone must fit a passing, neighbor, suspension or similar figure; only the escape tone is left by leap)",
            },
        ],
        principles: &[
            Principle {
                about: "seventh.short",
                text: "A seventh that sounds only briefly is usually heard as a passing or neighbour note rather than as part of the chord.",
                citation: 0,
                pages: "p. 247",
            },
            Principle {
                about: "seventh.long_enough",
                text: "A seventh that sounds for a good part of the chord is heard as part of it.",
                citation: 0,
                pages: "p. 247",
            },
            Principle {
                about: "seventh.struck_with_root",
                text: "A seventh began as a melodic figure, a passing note or a suspension; struck together with the root, it sounds as part of the chord instead.",
                citation: 1,
                pages: "p. 219",
            },
            Principle {
                about: "seventh.leap",
                text: "A note reached or left by a leap fits none of the usual figures of decoration, so a seventh that leaps is more likely part of the chord.",
                citation: 2,
                pages: "pp. 68–69",
            },
        ],
        explainers: &[Explainer::ChordClose(assess_seventh)],
        default_weight: 1.0,
        params: &[SEVENTH_SHARE_TARGET, LEAPING_SEVENTH_FACTOR],
        hooks: &[Hook::Chord(ChordHook::Close(seventh_evidence))],
    },
];

/// The cost of a segment whose third is never heard, against 1 for one whose root is never heard.
const MISSING_THIRD: Param = Param {
    index: 0,
    name: "missing_third",
    default: 0.5,
    unit: "ratio to a missing root",
    provenance: "chosen: 4e0fbe2, round 1 (Kostka, Payne and Almen 2023, p. 82, rank the third's omission after the fifth's and the root's); measured: sweeps/round7-constants.json, round 7 (0.25 / 0.375 / 0.75 / 1: tune full -0.16 / -0.02 / -0.15 / -0.35; kept)",
};
/// Share of the segment's duration at which the seventh costs nothing.
const SEVENTH_SHARE_TARGET: Param = Param {
    index: 0,
    name: "share_target",
    default: 0.5,
    unit: "share of the segment",
    provenance: "chosen: 4e0fbe2, round 1 (Kostka, Payne and Almen 2023, p. 247, let relative duration decide but give no share); measured: sweeps/round7-constants.json and round7-constants-refine.json, round 7 (0.25 / 0.375 / 0.625 / 0.75 / 1: tune full -0.25 / +0.01 / +0.17 / +0.12 / +0.08; 0.625 and 0.75 lower agreement-tune both offered by 1.0; kept)",
};
/// The share of the cost charged for a brief seventh approached or left by leap.
/// Such a seventh fits neither the suspension nor the passing figure it originated as,
/// but may still be another nonchord tone, such as an escape tone.
const LEAPING_SEVENTH_FACTOR: Param = Param {
    index: 1,
    name: "leaping_seventh_factor",
    default: 0.5,
    unit: "ratio",
    provenance: "measured: a3b7bff, round 3 (0: tune full +0.10 but both offered -0.14; 0.5: +0.06, both offered +0.01); measured: sweeps/round7-constants.json, round 7 (0 / 0.25 / 0.375 / 0.75 / 1: tune full -0.03 / +0.01 / +0.01 / -0.03 / -0.07; kept); measured: round 9, once sevenths approached by leap also counted, without the change to chord.seventh_rival (0.25 / 0.5 / 0.75: tune full -0.00 / +0.04 / -0.03 against the round 9 base; kept)",
};

fn seventh_evidence(context: &ChordCloseContext, params: &[f64]) -> f32 {
    assess_seventh(context, params, &mut Silent)
}

/// Scores a segment as `seventh_evidence` does, and records how long the seventh sounded,
/// whether it was struck with the root and whether it was approached or left by leap.
pub fn assess_seventh<R: Recorder>(context: &ChordCloseContext, params: &[f64], recorder: &mut R) -> f32 {
    let chord = context.segment.chord;
    if !chord.quality.is_seventh() {
        return 0.0;
    }
    let Some(seventh) = chord.members().nth(3) else {
        return 0.0;
    };
    let first = context.segment.start as usize;
    let sevenths = |finding: Finding| {
        let notes = context.slices.iter().enumerate().flat_map(|(i, s)| {
            s.notes
                .iter()
                .enumerate()
                .filter(|(_, n)| n.tpc == seventh && n.attacked)
                .map(move |(j, _)| (i, j))
        });
        notes.fold(finding, |f, (i, j)| f.note(first + i, j, "seventh"))
    };
    if let Some(i) = context.slices.iter().position(|s| attacks(s, seventh) && attacks(s, chord.root)) {
        if R::ON {
            recorder.record(sevenths(
                Finding::new("seventh", 0.0).at(first + i).condition("struck_with_root", Bears::For),
            ));
        }
        return 0.0;
    }
    let leaps = is_left_by_leap(context, seventh) || is_approached_by_leap(context, seventh);
    let factor = if leaps { LEAPING_SEVENTH_FACTOR.read(params) as f32 } else { 1.0 };
    let sounds_seventh = |slice: &&Slice| slice.notes.iter().any(|n| n.tpc == seventh);
    let heard: f64 = context.slices.iter().filter(sounds_seventh).map(|s| s.duration).sum();
    let share = heard / context.segment.duration.max(1e-9);
    let target = SEVENTH_SHARE_TARGET.read(params);
    let score = factor * ((share / target).min(1.0) - 1.0) as f32;
    if R::ON {
        let finding = Finding::new("seventh", score)
            .value("heard", heard)
            .value("duration", context.segment.duration)
            .value("share_target", target)
            .condition("never_struck_with_root", Bears::Against)
            .condition_if(leaps, "leap", Bears::For)
            .condition_if(share >= target, "long_enough", Bears::For)
            .condition_if(share < target, "short", Bears::Against);
        recorder.record(sevenths(finding));
    }
    score
}

/// Reports whether a note of the given spelling is attacked and then left by leap:
/// neither held into the next slice nor followed there by a note a step away.
fn is_left_by_leap(context: &ChordCloseContext, tpc: Tpc) -> bool {
    let slices = context.slices;
    (0..slices.len()).any(|i| {
        let next = slices.get(i + 1).or(context.next_slice.filter(|_| i + 1 == slices.len()));
        let is_left_by_step = |note: &&SliceNote| next.is_none_or(|n| continues_by_step(note, n));
        slices[i].notes.iter().filter(|n| n.attacked && n.tpc == tpc).any(|n| !is_left_by_step(&n))
    })
}

/// Reports whether a note of the given spelling is first heard within the segment by leap:
/// attacked after a slice of the segment that sounds no note at or a step from it.
fn is_approached_by_leap(context: &ChordCloseContext, tpc: Tpc) -> bool {
    let slices = context.slices;
    let Some(entry) = slices.iter().position(|s| s.notes.iter().any(|n| n.tpc == tpc)) else {
        return false;
    };
    if entry == 0 {
        return false;
    }
    let before = &slices[entry - 1];
    slices[entry]
        .notes
        .iter()
        .filter(|n| n.tpc == tpc)
        .all(|n| n.attacked && before.notes.iter().all(|o| (o.midi - n.midi).abs() > 2))
}

/// Reports whether the next slice holds the note over or attacks a note a step away from it.
fn continues_by_step(note: &SliceNote, next: &Slice) -> bool {
    let continues = |other: &SliceNote| {
        let interval = (other.midi - note.midi).abs();
        if other.attacked { (1..=2).contains(&interval) } else { interval == 0 }
    };
    next.notes.iter().any(continues)
}

fn attacks(slice: &Slice, tpc: Tpc) -> bool {
    slice.notes.iter().any(|n| n.attacked && n.tpc == tpc)
}

fn completeness(context: &ChordCloseContext, params: &[f64]) -> f32 {
    let segment = context.segment;
    let missing_root = if segment.has_heard_member(0) { 0.0 } else { 1.0 };
    let missing_third = if segment.has_heard_member(1) { 0.0 } else { MISSING_THIRD.read(params) as f32 };
    -(missing_root + missing_third)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::chord::hooks::ChordHistory;
    use crate::engine::model::ChordSegment;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};

    fn note(name: &str, attacked: bool) -> SliceNote {
        SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 0,
            attacked,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: 0,
        }
    }

    fn slice(notes: Vec<SliceNote>, duration: f64) -> Slice {
        Slice {
            start: 0.0,
            duration,
            notes,
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// A G7 segment four beats long that has heard its root, third and seventh.
    fn g7_segment() -> ChordSegment {
        let chord = Chord::new(tpc_from_name("G").unwrap(), Quality::DominantSeventh);
        ChordSegment { duration: 4.0, members_heard: 0b1011, ..chord_segment(chord) }
    }

    /// Scores a G7 segment: G and B for three beats, then F for one beat over a G that may be restruck.
    fn g7_seventh_evidence(root_restruck: bool) -> f32 {
        let slices = [
            slice(vec![note("G", true), note("B", true)], 3.0),
            slice(vec![note("G", root_restruck), note("F", true)], 1.0),
        ];
        let segment = g7_segment();
        seventh_evidence(
            &ChordCloseContext {
                segment: &segment,
                slices: &slices,
                next_slice: None,
                history: ChordHistory::empty(&[]),
            },
            &RULES[1].default_params(),
        )
    }

    /// Scores a G7 segment over a held G3, in which F5 (MIDI 77) is attacked for one beat of four,
    /// after the named note at the given MIDI number and before a slice attacking `next_midi`.
    fn g7_with_seventh_between(before: (&str, i32), next_midi: i32) -> f32 {
        let pitch = |name: &str, midi: i32, attacked: bool| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        let slices = [
            slice(vec![pitch("G", 55, true), pitch(before.0, before.1, true)], 3.0),
            slice(vec![pitch("G", 55, false), pitch("F", 77, true)], 1.0),
        ];
        let next = slice(vec![pitch("C", next_midi, true)], 1.0);
        let segment = g7_segment();
        seventh_evidence(
            &ChordCloseContext {
                segment: &segment,
                slices: &slices,
                next_slice: Some(&next),
                history: ChordHistory::empty(&[]),
            },
            &RULES[1].default_params(),
        )
    }

    #[test]
    fn a_brief_seventh_moving_by_step_costs_the_full_shortfall() {
        assert_eq!(g7_with_seventh_between(("G", 79), 76), -0.5);
    }

    #[test]
    fn a_brief_seventh_left_by_leap_costs_half() {
        assert_eq!(g7_with_seventh_between(("G", 79), 72), -0.25);
    }

    #[test]
    fn a_brief_seventh_approached_by_leap_costs_half() {
        assert_eq!(g7_with_seventh_between(("B", 71), 76), -0.25);
    }

    #[test]
    fn a_seventh_struck_with_the_root_costs_nothing() {
        assert_eq!(g7_seventh_evidence(true), 0.0);
    }

    #[test]
    fn a_brief_seventh_over_a_held_root_costs() {
        assert!(g7_seventh_evidence(false) < 0.0);
    }
}
