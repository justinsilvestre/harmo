//! The rule that hears a chord relabelled at a full attack and a chord held over it
//! as two levels of detail of the same music. A round 16 trial, off by default.

use crate::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.full_attack",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Hear a chord that changes on a slice where every sounding note, three or more, starts together, \
              and a chord held over such a slice, as two levels of detail of the same music. \
              When all voices are struck at once an analyst may label a new chord there, \
              often the same harmony in a new inversion or with its seventh added, \
              or keep the chord that was already sounding. When the next chord opens, it also opens after \
              the best hypothesis of the other kind, and that segmentation is held beside the beam, \
              at the other level of detail, so that its readings are offered without changing the order of the beam's.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 200 (a one-to-one framework, a chord struck in all voices on each beat, is \
                      embellished by passing tones and arpeggiations in single voices)",
        },
        Citation {
            source: SCHULTZ_ET_AL_2018,
            locator: "p. 68 (chorale textures are consistent and highly constrained, with few \
                      non-chord tones)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "ch. 24, pp. 330–331 (one may label all the chords or just the underlying harmonies, \
                      depending on the level of detail desired)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[FULL_ATTACK_NOTES, COST],
    hooks: &[Hook::Chord(ChordHook::Rival(full_attack_rival))],
}];

/// The fewest sounding notes for a slice struck all at once to count as a full attack.
const FULL_ATTACK_NOTES: Param = Param {
    index: 0,
    name: "full_attack_notes",
    default: 3.0,
    unit: "notes",
    provenance: "measured: b00871a, round 4 (3 or 4 notes; 3 gave tune RN +0.6 with the bass change, 4 gave +0.5); \
                 measured: sweeps/round7-constants.json, round 7 (2 / 4: tune RN -0.15 / -0.14; kept)",
};
/// How far below its lead-in a new segment scores when it opens after the rival rather than the best.
const COST: Param = Param {
    index: 1,
    name: "cost",
    default: 0.0,
    unit: "score",
    provenance: "chosen: as for chord.segmentation_rival, whose cost of 0 offered more than 0.5 in round 15",
};

/// The rule's one group, in which every segment either has been held over a full attack or has not.
const GROUP: u64 = 0xa77;

/// Places a segment by whether it has been held over a full attack after the slice that opened it.
fn full_attack_rival(context: &ChordRivalContext, params: &[f64]) -> Option<Rival> {
    let notes = FULL_ATTACK_NOTES.read(params) as usize;
    let is_held_over = context.slices.iter().skip(1).any(|slice| slice.is_struck_together(notes));
    Some(Rival {
        group: GROUP,
        member: is_held_over as u64,
        cost: COST.read(params) as f32,
        kind: RivalKind::Detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::{Slice, SliceNote};
    use crate::theory::chord::{Chord, Quality};

    /// Returns a slice of a C major triad, struck in every voice or with one voice held over.
    fn slice(is_struck_together: bool) -> Slice {
        let note = |(name, attacked): (&str, bool)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 0,
            attacked,
            onset_level: 2,
            part: 0,
            voice: 1,
            melody: false,
        };
        let notes = [("C", true), ("E", true), ("G", is_struck_together)];
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: notes.into_iter().map(note).collect(),
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Places a C major segment over slices, each struck together or not.
    fn place(attacks: &[bool]) -> Rival {
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        let segment = chord_segment(chord);
        let slices: Vec<Slice> = attacks.iter().map(|&a| slice(a)).collect();
        let context = ChordRivalContext { segment: &segment, slices: &slices, previous_slice: None };
        full_attack_rival(&context, &RULES[0].default_params()).unwrap()
    }

    #[test]
    fn a_chord_held_over_a_full_attack_and_one_opened_on_it_are_rivals() {
        assert!(place(&[true, true]).is_rival_of(place(&[true])));
    }

    #[test]
    fn a_chord_held_over_a_partial_attack_is_not_held_over_a_full_attack() {
        assert!(!place(&[true, false]).is_rival_of(place(&[true])));
    }

    #[test]
    fn two_chords_held_over_full_attacks_are_not_rivals() {
        assert!(!place(&[true, true]).is_rival_of(place(&[false, true, true])));
    }
}
