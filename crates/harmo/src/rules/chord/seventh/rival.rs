//! Rules that keep a major triad and the dominant seventh chord on its root as rival chords of one span.

use crate::engine::chord::hooks::{ChordHook, ChordRivalContext, Rival, RivalKind};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use std::hash::{DefaultHasher, Hash, Hasher};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.seventh_rival",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Keep a major triad and the dominant seventh chord on its root as rival chords of a span in which \
              the seventh sounds for only part of the span, however it is approached. Either chord is then \
              correct, so when the next chord opens, it opens after the best hypothesis with each chord.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 219 (a 7th that occupies only a portion of the chord's duration may be labeled \
                      as a 7th chord or as a triad with an NCT; either analysis is correct)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 220 (the approach to the 7th as a suspension, passing tone or neighbor tone \
                      figure, or else an appoggiatura figure)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[KIND],
    hooks: &[Hook::Chord(ChordHook::Rival(seventh_rival))],
}];

/// Where a segment opened after the rival chord is held: 0 in the beam, as a rival reading,
/// or 1 beside it, at another level of detail.
const KIND: Param = Param {
    index: 0,
    name: "kind",
    default: 0.0,
    unit: "switch",
    provenance: "measured: round 16, held beside the beam the reading ranked first stays the same (tune full +0.01 \
                 [-0.04,+0.06]) while agreement-tune chords offered by layer fall 1.22 [-1.77,-0.71] \
                 at an equal number offered; in the beam",
};

/// Groups a segment heard as a major triad or dominant seventh chord, by its root,
/// when its seventh sounds for part of the segment.
fn seventh_rival(context: &ChordRivalContext, params: &[f64]) -> Option<Rival> {
    let chord = context.segment.chord;
    if !matches!(chord.quality, Quality::Major | Quality::DominantSeventh) {
        return None;
    }
    let seventh = Chord::new(chord.root, Quality::DominantSeventh).members().nth(3)?;
    let sounds_seventh = |slice: &Slice| slice.notes.iter().any(|note| note.tpc == seventh);
    let slices = context.slices;
    if !slices.iter().any(sounds_seventh) || slices.iter().all(sounds_seventh) {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    chord.root.hash(&mut hasher);
    Some(Rival {
        group: hasher.finish(),
        member: chord.quality as u64,
        cost: 0.0,
        kind: RivalKind::from_param(KIND.read(params)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::ChordSegment;
    use crate::engine::test_layers::chord_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    /// A one-beat slice sounding the named notes at the given MIDI numbers, all attacked.
    fn slice(notes: &[(&str, i32)]) -> Slice {
        let note = |&(name, midi): &(&str, i32)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        let notes = notes.iter().map(note).collect();
        Slice {
            start: 0.0,
            duration: 1.0,
            notes,
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Groups a segment of the given chord, opening on slice 1, over the given slices,
    /// after the slice `before`.
    fn group(root: &str, quality: Quality, before: &Slice, slices: &[Slice]) -> Option<u64> {
        rival(root, quality, before, slices).map(|rival| rival.group)
    }

    /// Places a segment of the given chord, opening on slice 1, over the given slices,
    /// after the slice `before`.
    fn rival(root: &str, quality: Quality, before: &Slice, slices: &[Slice]) -> Option<Rival> {
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let segment = ChordSegment { start: 1, duration: 2.0, ..chord_segment(chord) };
        let context = ChordRivalContext { segment: &segment, slices, previous_slice: Some(before) };
        seventh_rival(&context, &RULES[0].default_params())
    }

    /// G major, then G with a passing F reached from G above it.
    fn passing_seventh() -> Vec<Slice> {
        vec![slice(&[("G", 43), ("B", 59), ("G", 67)]), slice(&[("G", 43), ("B", 59), ("F", 65)])]
    }

    fn opening() -> Slice {
        slice(&[("C", 48), ("E", 64), ("G", 67)])
    }

    #[test]
    fn a_major_triad_and_its_dominant_seventh_chord_share_a_group() {
        let triad = group("G", Quality::Major, &opening(), &passing_seventh());
        let seventh = group("G", Quality::DominantSeventh, &opening(), &passing_seventh());
        assert!(triad.is_some() && triad == seventh);
    }

    #[test]
    fn a_seventh_reached_by_leap_has_a_rival() {
        let slices = [slice(&[("G", 43), ("B", 59), ("D", 62)]), slice(&[("G", 43), ("B", 59), ("F", 65)])];
        assert!(group("G", Quality::Major, &opening(), &slices).is_some());
    }

    #[test]
    fn a_seventh_sounding_throughout_has_no_rival() {
        let slices = [slice(&[("G", 43), ("F", 65)]), slice(&[("G", 43), ("F", 65)])];
        assert_eq!(group("G", Quality::Major, &slice(&[("G", 67)]), &slices), None);
    }

    #[test]
    fn a_major_triad_and_its_dominant_seventh_chord_are_rivals() {
        let rival = |quality: Quality| rival("G", quality, &opening(), &passing_seventh());
        let (triad, seventh) = (rival(Quality::Major), rival(Quality::DominantSeventh));
        assert!(triad.zip(seventh).is_some_and(|(t, s)| t.is_rival_of(s)));
    }

    #[test]
    fn the_rivals_are_readings_by_default() {
        let rival = rival("G", Quality::Major, &opening(), &passing_seventh());
        assert_eq!(rival.map(|r| r.kind), Some(RivalKind::Reading));
    }

    #[test]
    fn the_kind_parameter_holds_the_rivals_at_another_level_of_detail() {
        let chord = Chord::new(tpc_from_name("G").unwrap(), Quality::Major);
        let segment = ChordSegment { start: 1, duration: 2.0, ..chord_segment(chord) };
        let (slices, before) = (passing_seventh(), opening());
        let context = ChordRivalContext { segment: &segment, slices: &slices, previous_slice: Some(&before) };
        assert_eq!(seventh_rival(&context, &[1.0]).map(|r| r.kind), Some(RivalKind::Detail));
    }

    #[test]
    fn a_minor_triad_has_no_rival() {
        let slices = [slice(&[("G", 43), ("Bb", 58), ("G", 67)]), slice(&[("G", 43), ("Bb", 58), ("F", 65)])];
        assert_eq!(group("G", Quality::Minor, &opening(), &slices), None);
    }
}
