//! Rules that keep a triad and the seventh chord a third below it, which adds a sixth to the triad,
//! as rival chords of one span: IV and ii65, I and vi7.

use crate::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.added_sixth_rival",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Keep a major or minor triad and the seventh chord a third below it, whose upper notes it forms, \
              as rival chords of a span in which the seventh chord's root sounds: IV beside ii65, I beside vi7, \
              iv beside iiø65. The seventh chord's root is the triad's added sixth, and the sonority may be heard \
              either way, so when the next chord opens, it opens after the best hypothesis with each chord.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 240 (a iiø65 closing a plagal cadence is perhaps better explained as a iv with an added \
                      6th, which accounts for its unresolved 7th)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 419 (Rameau heard the chord as a IV with an added 6th; you might prefer to label it \
                      a ii65; whichever analysis you choose, the cadence is plagal)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[KIND, ABOVE_BASS],
    hooks: &[Hook::Chord(ChordHook::Rival(added_sixth_rival))],
}];

/// Where a segment opened after the rival chord is held: 0 in the beam, as a rival reading,
/// or 1 beside it, at another level of detail.
const KIND: Param = Param {
    index: 0,
    name: "kind",
    default: 0.0,
    unit: "switch",
    provenance: "measured: r33-added-sixth, round 33, at rule weight 1 against r33-f10 (0 / 1: where experts \
                 disagree, both chords offered on tune +0.2 [+0.1, +0.3] / +0.1 [0.0, +0.2], but unexplained \
                 chord-alone alternatives per moment +0.0007 [+0.0004, +0.0011] / +0.0006 [+0.0004, +0.0008]; \
                 the rule stays at weight 0)",
};

/// Whether the added sixth must stay above the bass, so that the two chords share their bass (IV and ii65):
/// 1 to require it, 0 to allow the sixth as the lowest note.
const ABOVE_BASS: Param = Param {
    index: 1,
    name: "above_bass",
    default: 0.0,
    unit: "switch",
    provenance: "measured: r33-added-sixth, round 33, at rule weight 1 and kind 0 (1: both chords offered \
                 on tune +0.1 [0.0, +0.2], unexplained chord-alone alternatives per moment +0.0004 \
                 [+0.0001, +0.0006])",
};

/// The triad and the member of the rival group that a segment's chord is: the triad itself (member 0),
/// or the seventh chord whose upper three notes form it (member 1), with the note the seventh chord adds.
fn place(chord: Chord) -> Option<((Tpc, Quality), u64, Tpc)> {
    let r = chord.root;
    match chord.quality {
        Quality::MinorSeventh => Some(((r - 3, Quality::Major), 1, r)),
        Quality::HalfDiminishedSeventh => Some(((r - 3, Quality::Minor), 1, r)),
        Quality::MajorSeventh => Some(((r + 4, Quality::Minor), 1, r)),
        _ => None,
    }
}

/// The notes a third below a triad that make it the upper notes of a seventh chord, most usual first.
fn added_sixths(chord: Chord) -> &'static [i32] {
    match chord.quality {
        // A minor third below: the minor seventh chord (vi7 under I, ii7 under IV).
        Quality::Major => &[3],
        // A minor third below, the half-diminished seventh chord (iiø7 under iv),
        // or a major third below, the major seventh chord (VI7 under i).
        Quality::Minor => &[3, -4],
        _ => &[],
    }
}

/// Groups a triad with the seventh chord a third below it, by the triad, when the seventh chord's root sounds.
fn added_sixth_rival(context: &ChordRivalContext, params: &[f64]) -> Option<Rival> {
    let chord = context.segment.chord;
    let above_bass = ABOVE_BASS.read(params) != 0.0;
    let is_lowest = |slice: &Slice, tpc: Tpc| {
        slice.notes.iter().min_by_key(|n| n.midi).is_some_and(|lowest| lowest.tpc == tpc)
    };
    let sounds = |tpc: Tpc| {
        let slices = context.slices;
        slices.iter().any(|slice: &Slice| slice.notes.iter().any(|n| n.tpc == tpc))
            && !(above_bass && slices.iter().any(|slice| is_lowest(slice, tpc)))
    };
    let (triad, member) = match place(chord) {
        Some((triad, member, root)) => sounds(root).then_some((triad, member))?,
        None => {
            let added = added_sixths(chord).iter().map(|&offset| chord.root + offset);
            added.clone().find(|&tpc| sounds(tpc))?;
            ((chord.root, chord.quality), 0)
        }
    };
    let mut hasher = DefaultHasher::new();
    triad.hash(&mut hasher);
    Some(Rival { group: hasher.finish(), member, cost: 0.0, kind: RivalKind::from_param(KIND.read(params)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::ChordSegment;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    fn slice(names: &[&str]) -> Slice {
        let note = |(i, name): (usize, &&str)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 48 + 7 * i as i32,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: names.iter().enumerate().map(note).collect(),
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    fn rival(root: &str, quality: Quality, slices: &[Slice]) -> Option<Rival> {
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let segment = ChordSegment { start: 1, duration: 2.0, ..chord_segment(chord) };
        let context = ChordRivalContext { segment: &segment, slices, previous_slice: None };
        added_sixth_rival(&context, &RULES[0].default_params())
    }

    #[test]
    fn iv_and_ii65_are_rivals_where_the_sixth_sounds() {
        let slices = [slice(&["F", "A", "C"]), slice(&["F", "A", "D"])];
        let (triad, seventh) =
            (rival("F", Quality::Major, &slices), rival("D", Quality::MinorSeventh, &slices));
        assert!(triad.zip(seventh).is_some_and(|(t, s)| t.is_rival_of(s)));
    }

    #[test]
    fn iv_has_no_rival_where_no_sixth_sounds() {
        assert_eq!(rival("F", Quality::Major, &[slice(&["F", "A", "C"])]), None);
    }

    #[test]
    fn i_and_vi7_in_minor_are_rivals() {
        let slices = [slice(&["Ab", "C", "Eb", "G"])];
        let (triad, seventh) =
            (rival("C", Quality::Minor, &slices), rival("Ab", Quality::MajorSeventh, &slices));
        assert!(triad.zip(seventh).is_some_and(|(t, s)| t.is_rival_of(s)));
    }

    #[test]
    fn a_dominant_seventh_chord_is_left_to_its_own_rule() {
        assert_eq!(rival("G", Quality::DominantSeventh, &[slice(&["G", "B", "D", "F"])]), None);
    }
}
