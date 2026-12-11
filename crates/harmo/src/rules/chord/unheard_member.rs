//! A rule that charges a chord, slice by slice, for a root or seventh that its segment has not yet heard.

use crate::engine::chord::hooks::{ChordHook, ChordSliceContext, members_sounding};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::theory::chord::Quality;

pub const RULES: &[Rule] = &[Rule {
    id: "chord.unheard_member",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Avoid a chord whose root, or a seventh chord whose seventh, has not sounded in its segment so far. \
              Each slice costs its duration for each of the two not yet heard, so a listener who has heard \
              only a triad's notes holds the seventh chord on its root, or the chord whose root is missing, \
              as less likely for as long as the member stays unheard, rather than only once the segment ends.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 219 (a seventh chord is named where its 7th sounds for all or part of the chord's duration)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 224 (neither the root nor the 7th of a seventh chord can be omitted without losing its \
                      flavor); p. 237 (incomplete seventh chords must contain at least the root and the 7th)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 82 (an incomplete triad leaves out its fifth, not its root)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[LOOK_AHEAD_SWITCH],
    hooks: &[Hook::Chord(ChordHook::Slice(unheard_member))],
}];

/// Whether a member that sounds within the look-ahead of the slice counts as heard (1) or not (0).
const LOOK_AHEAD_SWITCH: Param = Param {
    index: 0,
    name: "look_ahead",
    default: 0.0,
    unit: "switch",
    provenance: "measured: r31-unheard-members, round 31 (against runs/round31/base2.json, rule weight 0.0625 / 0.125 / 0.25 / 0.5 / 1: off, tune full +0.05 / +0.11 / +0.09 / -0.35 / -1.55; on, +0.08 / +0.16 / +0.28 / +0.31 / +0.28, but the share of frames marked open rises 0.16 to 0.47 with no gain in key at the time; the rule stays at weight 0)",
};

const ROOT: usize = 0;
const SEVENTH: usize = 3;

/// Returns minus the slice's duration for each of the root and, in a seventh chord, the seventh
/// that the segment has not heard by the end of the slice.
fn unheard_member(context: &ChordSliceContext, params: &[f64]) -> f32 {
    let chord = context.chord;
    if context.slice.notes.is_empty() || is_augmented_sixth(chord.quality) {
        return 0.0;
    }
    let heard = context.members_heard | heard_ahead(context, params);
    let is_unheard = |member: usize| heard & (1 << member) == 0;
    let has_seventh = chord.quality.is_seventh();
    let unheard = u8::from(is_unheard(ROOT)) + u8::from(has_seventh && is_unheard(SEVENTH));
    -f32::from(unheard) * context.slice.duration as f32
}

/// Reports whether a quality is an augmented sixth, whose root is named by convention rather than heard.
fn is_augmented_sixth(quality: Quality) -> bool {
    matches!(quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth)
}

/// Returns the members that sound in the slices after this one that begin within the look-ahead,
/// or none when the look-ahead is off.
fn heard_ahead(context: &ChordSliceContext, params: &[f64]) -> u8 {
    if LOOK_AHEAD_SWITCH.read(params) == 0.0 {
        return 0;
    }
    let limit = context.slice.start + LOOK_AHEAD;
    let later = context.slices[context.index + 1..].iter().take_while(|s| s.start < limit - 1e-9);
    later.fold(0, |bits, slice| bits | members_sounding(context.chord, slice))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::{Slice, SliceNote};
    use crate::theory::chord::Chord;

    fn slice(start: f64, names: &[&str]) -> Slice {
        let note = |name: &&str| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 60,
            attacked: true,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: 0,
        };
        Slice {
            start,
            duration: 1.0,
            notes: names.iter().map(note).collect(),
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    fn score(chord: Chord, slices: &[Slice], index: usize, look_ahead: f64) -> f32 {
        let context = ChordSliceContext::at(slices, index, chord, index == 0);
        unheard_member(&context, &[look_ahead])
    }

    fn g7() -> Chord {
        Chord::new(tpc_from_name("G").unwrap(), Quality::DominantSeventh)
    }

    #[test]
    fn a_seventh_chord_over_its_triad_costs_the_slice() {
        assert_eq!(score(g7(), &[slice(0.0, &["G", "B", "D"])], 0, 0.0), -1.0);
    }

    #[test]
    fn a_triad_over_its_notes_costs_nothing() {
        let g = Chord::new(tpc_from_name("G").unwrap(), Quality::Major);
        assert_eq!(score(g, &[slice(0.0, &["G", "B", "D"])], 0, 0.0), 0.0);
    }

    #[test]
    fn a_seventh_chord_without_root_or_seventh_costs_twice() {
        assert_eq!(score(g7(), &[slice(0.0, &["B", "D"])], 0, 0.0), -2.0);
    }

    #[test]
    fn a_seventh_heard_earlier_in_the_segment_costs_nothing() {
        let slices = [slice(0.0, &["G", "F"]), slice(1.0, &["G", "B"])];
        let context = ChordSliceContext::at(&slices, 1, g7(), false).after_hearing(0b1001);
        assert_eq!(unheard_member(&context, &[0.0]), 0.0);
    }

    #[test]
    fn a_seventh_heard_within_the_look_ahead_costs_nothing_when_it_is_on() {
        let slices = [slice(0.0, &["G", "B"]), slice(1.0, &["F"])];
        assert_eq!(score(g7(), &slices, 0, 1.0), 0.0);
    }
}
