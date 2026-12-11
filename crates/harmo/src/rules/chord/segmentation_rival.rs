//! The rule that hears a chord that changed lately and a chord held longer
//! as two levels of detail of the same music.

use crate::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.segmentation_rival",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Hear a chord that changed lately and a chord held longer as two levels of detail of the \
              latest music, since a brief chord may be labeled as a harmony of its own or left as an \
              embellishment within a longer one, as the level of detail desired. When the next chord \
              opens, it also opens after the best hypothesis of the other kind, and that segmentation is \
              held beside the beam, at the other level of detail, so that its readings are offered \
              without changing the order of the beam's.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 221–222 (the most common harmonic ambiguity is whether something is a chord or \
                      an ornamental event, as with passing chords; the compatibility rule favours the chord, \
                      the strong beat rule the ornament, and we may hear it both ways at once, as surface \
                      harmonies elaborating more prolonged ones)",
        },
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 206–207 (a listener keeps several analyses at once and abandons only \
                      implausible ones)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "ch. 24, pp. 330–331 (passing and neighbor chords: one may label all the chords or \
                      just the underlying harmonies, depending on the level of detail desired)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 99 (a chord's domain is expanded by subsidiary chords, a prolongation)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 119 (parallel sixth chords as passing chords, not functioning in their usual \
                      manner); p. 137 (passing six-fours have a weak harmonic function, and some theorists \
                      give them no Roman numeral)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[HORIZON, COST],
    hooks: &[Hook::Chord(ChordHook::Rival(segmentation_rival))],
}];

/// How long a chord counts as having begun lately.
const HORIZON: Param = Param {
    index: 0,
    name: "horizon",
    default: 2.0,
    unit: "quarter notes",
    provenance: "chosen: the offer lag, the time after a moment at which readings are offered for it \
                 (round 14, with the rivals in the beam: 1 quarter with a cost of 0.5 gave tune full -0.06, \
                 full eq -0.08 [-0.15,-0.01])",
};
/// How far below its lead-in a new segment scores when it opens after the rival rather than the best.
const COST: Param = Param {
    index: 1,
    name: "cost",
    default: 0.0,
    unit: "score",
    provenance: "measured: round 15, with the other level of detail held beside the beam, where the cost \
                 changes only the offered readings: at an equal number offered on agreement-tune, \
                 0 offers more of both analysts' chords by layer than 0.5 (+2.3 against +1.8)",
};

/// The rule's one group, in which every segment is either recent or held.
const GROUP: u64 = 0x5e9;

/// Places a segment as recent, when it has lasted less than the horizon, or as held.
fn segmentation_rival(context: &ChordRivalContext, params: &[f64]) -> Option<Rival> {
    let is_recent = context.segment.duration < HORIZON.read(params);
    Some(Rival {
        group: GROUP,
        member: is_recent as u64,
        cost: COST.read(params) as f32,
        kind: RivalKind::Detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::ChordSegment;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};

    /// Places a C major segment that has lasted the given number of quarter notes.
    fn place(duration: f64) -> Rival {
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        let segment = ChordSegment { duration, ..chord_segment(chord) };
        let context = ChordRivalContext { segment: &segment, slices: &[], previous_slice: None };
        segmentation_rival(&context, &RULES[0].default_params()).unwrap()
    }

    #[test]
    fn a_brief_chord_and_a_held_chord_are_rivals() {
        assert!(place(0.5).is_rival_of(place(4.0)));
    }

    #[test]
    fn two_brief_chords_are_not_rivals() {
        assert!(!place(0.5).is_rival_of(place(1.0)));
    }
}
