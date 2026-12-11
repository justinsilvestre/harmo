//! A rule that hears a complete triad sounding over a bass newly struck on a strong beat as a chord.

use crate::engine::chord::hooks::{ChordHook, ChordSliceContext};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::pitch_class;
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.struck_triad",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Where the bass is struck on a new note on a downbeat or half bar, and the notes sounding with it are \
              exactly a major or minor triad in root position or first inversion, avoid a chord that leaves out \
              one of them. Such a slice is costed by its duration, up to a quarter note. Ornamental tones fall \
              preferably off the beat, so a bass that arrives on a strong beat under a whole triad is heard as \
              the bass of that triad rather than as a passing or neighbouring note. A triad sounding as a six-four \
              is left out, since a six-four is unstable and stands for another harmony.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 153–154 (HPR 4: ornamental dissonances are preferably metrically weak)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 134 (the real bass note depends on metric placement, duration and register)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 133 (the six-four is unstable and is not used as a substitute for root position or \
                      first inversion); p. 135 (the cadential six-four does not represent a tonic triad)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[LEVEL],
    hooks: &[Hook::Chord(ChordHook::Slice(struck_triad))],
}];

/// The weakest metric level at which a struck bass counts.
const LEVEL: Param = Param {
    index: 0,
    name: "level",
    default: 3.0,
    unit: "metric level",
    provenance: "measured: r32-struck-triad, round 32 (the half bar and downbeat, as for chord.ornamental_dissonance's \
                 bass_level; on every beat, level 2, the rule also lowered how often both experts' chords and keys \
                 are offered where they differ, at weights 0.25 to 1)",
};

/// The longest stretch of a slice, in quarter notes, that the rule charges for.
const LONGEST: f64 = 1.0;

/// Returns minus the slice's duration, up to a quarter note, when the slice strikes a new bass on a strong beat
/// under exactly a root-position or first-inversion major or minor triad that the chord does not contain whole.
fn struck_triad(context: &ChordSliceContext, params: &[f64]) -> f32 {
    let slice = context.slice;
    if f64::from(slice.metric_level) < LEVEL.read(params) {
        return 0.0;
    }
    let Some(bass) = slice.bass().filter(|b| b.attacked) else { return 0.0 };
    let bass_pc = pitch_class(bass.tpc);
    let before = context.index.checked_sub(1).and_then(|i| context.slices[i].bass());
    if before.is_none_or(|b| pitch_class(b.tpc) == bass_pc) {
        return 0.0;
    }
    let sounding = slice.notes.iter().fold(0u16, |set, n| set | 1 << pitch_class(n.tpc));
    let Some(root) = triad_root(sounding) else { return 0.0 };
    if (root + 7) % 12 == bass_pc {
        return 0.0;
    }
    let chord = context.chord.members().fold(0u16, |set, tpc| set | 1 << pitch_class(tpc));
    if chord & sounding == sounding {
        return 0.0;
    }
    -(slice.duration.min(LONGEST) as f32)
}

/// Returns the root's pitch class of a set of pitch classes that is exactly a major or minor triad.
fn triad_root(set: u16) -> Option<u8> {
    if set.count_ones() != 3 {
        return None;
    }
    (0..12u8).find(|&root| {
        let at = |interval: u8| 1u16 << ((root + interval) % 12);
        set == at(0) | at(4) | at(7) || set == at(0) | at(3) | at(7)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::{Slice, SliceNote};
    use crate::theory::chord::{Chord, Quality};

    fn slice(notes: &[(&str, i32)], level: u8) -> Slice {
        let note = |&(name, midi): &(&str, i32)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked: true,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: level,
        };
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: notes.iter().map(note).collect(),
            measure: 0,
            metric_level: level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Scores the second of two slices against a chord: an F major triad over A, then `next`.
    fn score(next: Slice, root: &str, quality: Quality) -> f32 {
        let slices = [slice(&[("A", 45), ("C", 60), ("F", 65)], 4), next];
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let context = ChordSliceContext::at(&slices, 1, chord, false);
        struck_triad(&context, &RULES[0].default_params())
    }

    /// D minor struck over D.
    fn d_minor(level: u8) -> Slice {
        slice(&[("D", 50), ("A", 57), ("F", 65), ("F", 77)], level)
    }

    #[test]
    fn a_chord_that_leaves_out_the_struck_bass_costs() {
        assert_eq!(score(d_minor(3), "F", Quality::Major), -1.0);
    }

    #[test]
    fn the_struck_triad_costs_nothing() {
        assert_eq!(score(d_minor(3), "D", Quality::Minor), 0.0);
    }

    #[test]
    fn a_seventh_chord_that_holds_the_triad_costs_nothing() {
        assert_eq!(score(d_minor(3), "B", Quality::HalfDiminishedSeventh), 0.0);
    }

    #[test]
    fn a_bass_struck_on_a_weaker_beat_costs_nothing() {
        assert_eq!(score(d_minor(2), "F", Quality::Major), 0.0);
    }

    #[test]
    fn a_six_four_costs_nothing() {
        let six_four = slice(&[("C", 48), ("F", 53), ("A", 57)], 3);
        assert_eq!(score(six_four, "C", Quality::Major), 0.0);
    }

    #[test]
    fn a_bass_that_stays_costs_nothing() {
        let same_bass = slice(&[("A", 45), ("D", 62), ("F", 65)], 3);
        assert_eq!(score(same_bass, "F", Quality::Major), 0.0);
    }
}
