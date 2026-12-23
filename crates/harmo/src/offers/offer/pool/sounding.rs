//! What the notes sounding at the moment itself say of a chord: how many lie outside it, whether they state it, and
//! whether it is one they leave open (decisions 47, 49 and 50 of docs/design/listener-state.md).

use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::SliceNote;
use crate::theory::chord::{Chord, QUALITIES, Quality};

/// How many notes outside a chord, sounding together, are heard as a harmony of their own: "when three or more
/// ornamental tones are combined, there is a strong tendency to hear them as a harmony" (Temperley 2001, p. 161).
const HARMONY_OF_THEIR_OWN: usize = 3;

/// The places of a chord's members, counted from its root.
const ROOT: usize = 0;
const FIFTH: usize = 2;
const SEVENTH: usize = 3;

/// Reports whether every note sounding is a member of the chord.
pub fn holds_every_note(notes: &[SliceNote], chord: Chord) -> bool {
    notes.iter().all(|note| chord.member_index_enharmonic(note.tpc).is_some())
}

/// Reports whether the notes sounding state the chord: all are members of it, and its root, third and any seventh are
/// among them.
pub fn state(notes: &[SliceNote], chord: Chord) -> bool {
    let members = members_sounding(notes, chord);
    holds_every_note(notes, chord)
        && (0..chord.members().count()).all(|member| member == FIFTH || members.contains(&member))
}

/// Reports whether three or more pitches sound that together state a chord, whichever it is.
pub fn state_a_whole_chord(notes: &[SliceNote]) -> bool {
    let on = |root: Tpc| QUALITIES.iter().any(|&quality| state(notes, Chord::new(root, quality)));
    count_pitches(notes) >= 3 && notes.iter().any(|note| on(note.tpc))
}

/// Reports whether the notes sounding leave a chord over a bass open, though members of it may be silent. Every note is a
/// member of it, two or more members sound, and:
/// - a triad needs its fifth, unless that is perfect, since the fifth tells a diminished or augmented triad from the triad
///   on its root. Two notes of a triad may be a harmony (Condit-Schultz et al. 2018, p. 68), but not of a six-four, which
///   is used only in a few set ways (Kostka, Payne and Almén 2023, pp. 133–140): that is our inference;
/// - a seventh chord needs its root and seventh, since neither "can be omitted without losing the flavor of the seventh
///   chord", while in the dominant seventh "examples with the 3rd omitted are not rare" (Kostka, Payne and Almén 2023,
///   p. 224). A leading-tone seventh needs a third note as well, and the other seventh chords are not left open; both
///   are our inference.
pub fn leave_open(notes: &[SliceNote], chord: Chord, bass: Tpc) -> bool {
    let members = members_sounding(notes, chord);
    let has = |member| members.contains(&member);
    let is_six_four = chord.member_index_enharmonic(bass) == Some(FIFTH);
    let is_open = match chord.quality {
        Quality::Major | Quality::Minor => !is_six_four,
        Quality::Diminished | Quality::Augmented => has(FIFTH) && !is_six_four,
        Quality::DominantSeventh => has(ROOT) && has(SEVENTH),
        Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            has(ROOT) && has(SEVENTH) && members.len() >= 3
        }
        _ => false,
    };
    is_open && members.len() >= 2 && holds_every_note(notes, chord)
}

/// Returns one of the notes given, all outside a chord, where they are so many different pitches that they are heard as a
/// harmony of their own.
pub fn harmony_of_their_own(outside: &[SliceNote]) -> Option<SliceNote> {
    outside.first().filter(|_| count_pitches(outside) >= HARMONY_OF_THEIR_OWN).copied()
}

/// How many different pitch classes the notes hold.
fn count_pitches(notes: &[SliceNote]) -> usize {
    let classes = notes.iter().fold(0u16, |set, note| set | 1 << pitch_class(note.tpc));
    classes.count_ones() as usize
}

/// Returns the members of the chord that sound, by their place from the root, each once.
fn members_sounding(notes: &[SliceNote], chord: Chord) -> Vec<usize> {
    let mut members: Vec<usize> =
        notes.iter().filter_map(|note| chord.member_index_enharmonic(note.tpc)).collect();
    members.sort_unstable();
    members.dedup();
    members
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    /// Returns the notes of the names given, lowest first.
    fn notes(names: &[&str]) -> Vec<SliceNote> {
        let note = |(place, name): (usize, &&str)| {
            let tpc = tpc_from_name(name).unwrap();
            let midi = 36 + 12 * place as i32 + i32::from(pitch_class(tpc));
            SliceNote { tpc, midi, attacked: true, part: 0, voice: 0, melody: false, onset_level: 4 }
        };
        names.iter().enumerate().map(note).collect()
    }

    fn chord(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    /// Reports whether the notes named, lowest first, leave the chord open over the lowest of them.
    fn is_open(names: &[&str], root: &str, quality: Quality) -> bool {
        leave_open(&notes(names), chord(root, quality), tpc_from_name(names[0]).unwrap())
    }

    #[test]
    fn a_dominant_seventh_is_left_open_while_its_third_is_silent() {
        assert!(is_open(&["E", "B", "D"], "E", Quality::DominantSeventh));
    }

    #[test]
    fn a_dominant_seventh_is_not_left_open_while_its_root_is_silent() {
        assert!(!is_open(&["B", "D"], "E", Quality::DominantSeventh));
    }

    #[test]
    fn a_minor_seventh_is_not_left_open_while_its_third_is_silent() {
        assert!(!is_open(&["E", "B", "D"], "E", Quality::MinorSeventh));
    }

    #[test]
    fn a_leading_tone_seventh_with_one_member_silent_is_left_open() {
        assert!(is_open(&["B", "D", "Ab"], "B", Quality::DiminishedSeventh));
    }

    #[test]
    fn a_chord_that_lacks_a_note_sounding_is_not_left_open() {
        assert!(!is_open(&["E", "B", "D"], "E", Quality::Major));
    }

    #[test]
    fn a_triad_with_its_third_silent_is_left_open() {
        assert!(is_open(&["Ab", "Eb"], "Ab", Quality::Major));
    }

    #[test]
    fn a_six_four_with_a_member_silent_is_not_left_open() {
        assert!(!is_open(&["Eb", "Ab"], "Ab", Quality::Major));
    }

    #[test]
    fn a_diminished_triad_is_not_left_open_while_its_fifth_is_silent() {
        assert!(!is_open(&["E", "G"], "E", Quality::Diminished));
    }

    #[test]
    fn one_pitch_leaves_no_chord_open() {
        assert!(!is_open(&["Ab", "Ab"], "Ab", Quality::Major));
    }

    #[test]
    fn three_pitches_are_a_harmony_of_their_own() {
        assert!(harmony_of_their_own(&notes(&["A", "C", "F"])).is_some());
    }

    #[test]
    fn two_pitches_are_not_a_harmony_of_their_own_however_doubled() {
        assert!(harmony_of_their_own(&notes(&["A", "C", "A"])).is_none());
    }

    #[test]
    fn a_triad_with_its_third_silent_is_not_stated() {
        assert!(!state(&notes(&["C", "G"]), chord("C", Quality::Major)));
    }
}
