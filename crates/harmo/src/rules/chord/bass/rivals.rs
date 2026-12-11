//! The rule that hears rival bass notes for a chord segment, each giving the same chord in
//! another inversion.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::chord::hooks::{ChordHook, RivalKind};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;

pub const RULES: &[Rule] = &[Rule {
    id: "chord.bass_rivals",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Hear the lowest chord tone struck in a segment's opening slice as a rival to its bass, \
              opened as its own chord hypothesis, a little less likely, once a lower chord tone takes \
              the bass: the struck note then stays the bass however the bass line moves later. The \
              segment's lowest chord tone, with no exception for an offbeat fifth, can be heard as a \
              second rival. The lowest chord tone of the bass part, the sounding part lowest in score \
              order, can be heard as a third rival where another part dips below it. Runs after \
              `chord.bass_note`, whose lowest chord tone it reads.",
    citations: &[
        Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 21 (the bass is the lowest voice)" },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 115 (in a bass arpeggiation the bass note struck with the chord is the primary \
                      one, and the arpeggiated notes belong to the same harmony)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (the real bass note depends on metric placement, duration and register, \
                      so analysts may hear it differently)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[OPENING_RIVAL, LOWEST_RIVAL, KIND, PART_RIVAL],
    hooks: &[Hook::Chord(ChordHook::BassRival(hear_rivals))],
}];

/// Whether the lowest chord tone of the opening slice is heard as a rival: 1 to hear it, 0 not to.
const OPENING_RIVAL: Param = Param {
    index: 0,
    name: "opening_rival",
    default: 1.0,
    unit: "switch",
    provenance: "chosen: Kostka, Payne and Almen 2023, p. 115 (the bass struck with the chord)",
};
/// Whether the segment's lowest chord tone is heard as a rival: 1 to hear it, 0 not to.
const LOWEST_RIVAL: Param = Param {
    index: 1,
    name: "lowest_rival",
    default: 0.0,
    unit: "switch",
    provenance: "measured: round 9, see the commit weighting this rule (with the opening rival, at weight 1: \
                 tune offered +0.00, agreement-tune chords offered by layer where analysts differ +0.08; \
                 the opening rival alone gives the rest of the gain; off)",
};

/// Where the hypotheses that read a segment following a rival are held: 0 in the beam,
/// as rival readings, or 1 beside it, at another level of detail.
const KIND: Param = Param {
    index: 2,
    name: "kind",
    default: 0.0,
    unit: "switch",
    provenance: "measured: round 16, held beside the beam the reading ranked first stays the same (tune full +0.01 \
                 [-0.02,+0.05]), and with 16 hypotheses held there agreement-tune chords offered by layer \
                 fall 0.73 [-1.72,+0.18] at about an equal number offered; in the beam",
};

/// Whether the lowest chord tone of the bass part is heard as a rival where another part sounds
/// lower: 1 to hear it, 0 not to.
const PART_RIVAL: Param = Param {
    index: 3,
    name: "part_rival",
    default: 0.0,
    unit: "switch",
    provenance: "measured: round 23 (the expert's chord is held in the beam in 1.7k \
                 more uncredited inversion frames of tune, but the reading ranked first keeps the lowest note: tune \
                 full +0.01 [+0.00,+0.02] from key errors, inversion -8 frames; agreement-tune unchanged); off",
};

/// The index of each rival in the bass evidence.
const OPENING: usize = 0;
const LOWEST: usize = 1;
const PART: usize = 2;

/// Records the opening bass and offers the rivals, and gives a segment that follows a rival
/// that rival's note as its bass.
fn hear_rivals(mut bass: Bass, note: &BassNote, params: &[f64]) -> Bass {
    let is_lower = bass.opening.is_none_or(|(midi, _)| note.midi < midi);
    if note.opens_segment && is_lower {
        bass.opening = Some((note.midi, note.tpc));
    }
    if note.is_bass_part && bass.part_lowest.is_none_or(|(midi, _)| note.midi < midi) {
        bass.part_lowest = Some((note.midi, note.tpc));
    }
    let is_undercut = |(midi, _): &(i32, _)| bass.lowest.is_some_and(|(lowest, _)| lowest < *midi);
    bass.rivals[OPENING] = bass.opening.filter(|_| OPENING_RIVAL.read(params) != 0.0);
    bass.rivals[LOWEST] = bass.lowest.filter(|_| LOWEST_RIVAL.read(params) != 0.0);
    bass.rivals[PART] = bass.part_lowest.filter(is_undercut).filter(|_| PART_RIVAL.read(params) != 0.0);
    bass.rival_kind = RivalKind::from_param(KIND.read(params));
    if bass.follows > 0 {
        bass.note = bass.rivals[bass.follows as usize - 1];
    }
    bass
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};

    /// A chord tone of C major that is its slice's bass, in the opening slice or later.
    fn note(midi: i32, name: &str, opens_segment: bool) -> BassNote {
        let tpc = tpc_from_name(name).unwrap();
        let member = Chord::new(tpc_from_name("C").unwrap(), Quality::Major).member_index(tpc).unwrap();
        BassNote {
            midi,
            tpc,
            member,
            is_slice_bass: true,
            attacked: true,
            is_bass_part: true,
            metric_level: 1,
            opens_segment,
        }
    }

    /// Hears the notes with both bass rules and both rivals, following the given bass (0 = the bass itself).
    fn heard(notes: &[BassNote], follows: u8) -> Bass {
        let params = crate::rules::chord::bass::note::RULES[0].default_params();
        let &Hook::Chord(ChordHook::Bass(bass_note)) = &crate::rules::chord::bass::note::RULES[0].hooks[0]
        else {
            unreachable!()
        };
        let start = Bass { follows, ..Bass::default() };
        let own = [1.0, 1.0, 0.0, 1.0];
        notes.iter().fold(start, |bass, n| hear_rivals(bass_note(bass, n, &params), n, &own))
    }

    #[test]
    fn the_opening_rival_keeps_the_note_struck_with_the_chord() {
        let bass = heard(&[note(52, "E", true), note(48, "C", false)], 1);
        assert_eq!(bass.note.map(|(midi, _)| midi), Some(52));
    }

    #[test]
    fn the_lowest_rival_takes_an_offbeat_fifth_below_the_root() {
        let bass = heard(&[note(48, "C", true), note(43, "G", false)], 2);
        assert_eq!(bass.note.map(|(midi, _)| midi), Some(43));
    }

    #[test]
    fn a_rival_switched_off_is_not_heard() {
        let &Hook::Chord(ChordHook::Bass(bass_note)) = &crate::rules::chord::bass::note::RULES[0].hooks[0]
        else {
            unreachable!()
        };
        let start = note(52, "E", true);
        let bass =
            bass_note(Bass::default(), &start, &crate::rules::chord::bass::note::RULES[0].default_params());
        assert_eq!(hear_rivals(bass, &start, &[0.0, 1.0, 0.0, 0.0]).rivals[OPENING], None);
    }

    #[test]
    fn the_lowest_rival_is_off_by_default() {
        let start = Bass { lowest: Some((43, tpc_from_name("G").unwrap())), ..Bass::default() };
        let bass = hear_rivals(start, &note(48, "C", true), &RULES[0].default_params());
        assert_eq!(bass.rivals[LOWEST], None);
    }

    #[test]
    fn the_rivals_are_readings_by_default() {
        let bass = hear_rivals(Bass::default(), &note(48, "C", true), &RULES[0].default_params());
        assert_eq!(bass.rival_kind, RivalKind::Reading);
    }

    #[test]
    fn the_kind_parameter_holds_the_rivals_at_another_level_of_detail() {
        let bass = hear_rivals(Bass::default(), &note(48, "C", true), &[1.0, 0.0, 1.0, 0.0]);
        assert_eq!(bass.rival_kind, RivalKind::Detail);
    }

    /// A chord tone of C major sounding in an upper part, below the bass part.
    fn upper_part(midi: i32, name: &str) -> BassNote {
        BassNote { is_bass_part: false, ..note(midi, name, true) }
    }

    #[test]
    fn the_part_rival_keeps_the_bass_part_over_a_lower_upper_part() {
        let notes = [BassNote { is_slice_bass: false, ..note(52, "E", true) }, upper_part(48, "C")];
        assert_eq!(heard(&notes, 3).note.map(|(midi, _)| midi), Some(52));
    }

    #[test]
    fn the_part_rival_is_not_heard_while_the_bass_part_sounds_lowest() {
        let bass = heard(&[note(48, "C", true), upper_part(52, "E")], 0);
        assert_eq!(bass.rivals[PART], None);
    }

    #[test]
    fn the_part_rival_is_off_by_default() {
        let start = Bass { lowest: Some((48, tpc_from_name("C").unwrap())), ..Bass::default() };
        let bass = hear_rivals(start, &note(52, "E", true), &RULES[0].default_params());
        assert_eq!(bass.rivals[PART], None);
    }

    #[test]
    fn a_segment_following_the_bass_keeps_the_bass_rule_decision() {
        let bass = heard(&[note(52, "E", true), note(48, "C", false)], 0);
        assert_eq!(bass.note.map(|(midi, _)| midi), Some(48));
    }
}
