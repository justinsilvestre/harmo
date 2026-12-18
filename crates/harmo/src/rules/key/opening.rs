//! The key at the opening, on trial in the search that holds a listener state (`--listener-state 1`).
//!
//! Before any key is held, a listener holds the keys whose scale holds the notes heard so far, one unsettled
//! reading. This is the elimination model of Longuet-Higgins and Steedman as Temperley describes it, which
//! "eliminates all keys whose scales do not contain that pitch" and, where a step would eliminate every key,
//! undoes it (Temperley 2001, p. 169). A minor key's scale has both forms of its sixth and seventh degrees.
//! Temperley's objection that a chromatic note does not eliminate a key in perception (p. 169) concerns a key
//! already held, not the opening.

use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::score::lines::{Adjacent, onset_index, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// Reports whether the key's scale holds every note sounding in the slice.
pub fn holds_notes(key: Key, slice: &Slice) -> bool {
    slice.notes.iter().all(|note| key.is_scale_tone(note.tpc))
}

/// Reports whether the notes heard up to slice `last` leave the key possible at the opening: no slice up to it
/// rules the key out (`rules_out_at`).
pub fn holds_notes_so_far(key: Key, slices: &[Slice], last: usize) -> bool {
    if !is_on(Alternative::OpeningChromaticTone) {
        return slices.iter().take(last + 1).all(|slice| holds_notes(key, slice));
    }
    let tonic = first_tonic(key, slices, last);
    (0..=last.min(slices.len().saturating_sub(1))).all(|index| !rules_out(key, slices, index, tonic))
}

/// Reports whether the notes heard at slice `index` rule the key out at the opening: a note outside its scale
/// sounds there. With `Alternative::OpeningChromaticTone`, a note outside the scale heard after the key's tonic
/// triad has sounded with its root in the bass is a chromatic tone in the key, as the chromatic notes of
/// Temperley's figure 7.1a "do not prevent a strong implication of C major" (2001, p. 169); a chromatic neighbour
/// or passing tone, or the leading tone of an applied chord, moves by half step to a note of the key (Kostka, Payne
/// and Almén 2023, pp. 196, 256). It rules the key out only where its line goes on for three notes without reaching
/// the note of the scale a half step from it, at the third of them (`FOLLOWERS`), or where the notes sounding with it
/// state a triad holding it that is no chromatic chord of the key (`states_foreign_triad`).
pub fn rules_out_at(key: Key, slices: &[Slice], index: usize) -> bool {
    if !is_on(Alternative::OpeningChromaticTone) {
        return !holds_notes(key, &slices[index]);
    }
    rules_out(key, slices, index, first_tonic(key, slices, index))
}

/// The slice up to `last` at which the notes state a tonic triad first, and the key it is the tonic of, where that
/// key is `key`: the key whose tonic sounded first, a "primacy factor" at the beginning of a piece (Temperley 2001,
/// p. 192), since a piece usually begins on its tonic (Caplin 2024, p. 7). A later triad in root position, as the
/// dominant in the first bar, has no such standing.
pub fn first_tonic(key: Key, slices: &[Slice], last: usize) -> Option<usize> {
    first_key(slices, last).filter(|&(_, first)| first == key).map(|(at, _)| at)
}

/// The first slice up to `last` at which the notes state a major or minor triad as a tonic (`states_tonic`): in root
/// position with its third sounding, the fifth, often left out, not required (Kostka, Payne and Almén 2023, p. 82),
/// or whole over another of its members, as the tonic in first inversion that opens Mozart's K. 576/iii; and the key
/// whose tonic it is.
pub fn first_key(slices: &[Slice], last: usize) -> Option<(usize, Key)> {
    slices.iter().take(last + 1).enumerate().find_map(|(at, slice)| {
        let sounds = |tpc| slice.notes.iter().any(|n| n.tpc == tpc);
        let stated = |(root, quality): (i32, Quality)| {
            let tonic = Chord::new(root, quality);
            let (third, fifth) = (sounds(root + quality.template()[1]), sounds(root + quality.template()[2]));
            third && (states_tonic(tonic, slice, true) || fifth && states_tonic(tonic, slice, false))
        };
        let candidates = slice.notes.iter().flat_map(|n| [(n.tpc, Quality::Major), (n.tpc, Quality::Minor)]);
        candidates
            .filter(|&c| stated(c))
            .map(|(root, quality)| {
                let mode = if quality == Quality::Major { Mode::Major } else { Mode::Minor };
                (at, Key::new(root, mode))
            })
            .next()
    })
}

fn rules_out(key: Key, slices: &[Slice], index: usize, tonic: Option<usize>) -> bool {
    let chromatic = |note: &SliceNote| !key.is_scale_tone(note.tpc);
    let tolerated = |at: usize, note: &SliceNote| tonic.is_some_and(|t| t < onset_index(slices, at, note));
    let slice = &slices[index];
    if slice.notes.iter().any(|note| chromatic(note) && !tolerated(index, note)) {
        return true;
    }
    if states_foreign_triad(key, slice) {
        return true;
    }
    let resolves = |from: &SliceNote, to: &SliceNote| (from.midi - to.midi).abs() == 1 && !chromatic(to);
    slice.notes.iter().filter(|note| note.attacked).any(|note| {
        // The note and the notes of its line before it, each a new pitch, latest first, back to the one it is the
        // last follower of; a note struck again at its pitch goes on as the same tone.
        let mut line = vec![(index, *note)];
        while line.len() <= FOLLOWERS {
            let last = line.len() - 1;
            let (at, tone) = line[last];
            let Adjacent::Note { slice, index } = previous_in_line(slices, at, &tone) else { return false };
            let before = slices[slice].notes[index];
            match before.midi == tone.midi {
                true if last == 0 => return false,
                true => line[last] = (slice, before),
                false => line.push((slice, before)),
            }
        }
        let (at, tone) = line[FOLLOWERS];
        chromatic(&tone) && tolerated(at, &tone) && !line[..FOLLOWERS].iter().any(|(_, n)| resolves(&tone, n))
    })
}

/// Whether the notes sounding state whole a major, minor or diminished triad holding a note outside the key's
/// scale that is no chromatic chord of the key: an applied dominant or leading-tone triad of a degree whose own
/// triad is major or minor (Kostka, Payne and Almén 2023, pp. 256, 273), a triad borrowed from the parallel
/// mode (p. 357), or the Neapolitan (p. 364). Such a triad is a chord of another key, as F♯–A♯–C♯ after a C major
/// tonic is no chord of C major.
fn states_foreign_triad(key: Key, slice: &Slice) -> bool {
    let sounds = |tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let qualities = [Quality::Major, Quality::Minor, Quality::Diminished];
    slice.notes.iter().any(|root| {
        qualities.iter().any(|&quality| {
            let chord = Chord::new(root.tpc, quality);
            let whole = quality.template().iter().all(|&i| sounds(chord.root + i));
            let foreign = chord.members().any(|member| !key.is_scale_tone(member));
            whole && foreign && !is_chromatic_chord(key, chord)
        })
    })
}

/// Whether the triad is a chromatic chord of the key (`states_foreign_triad`).
fn is_chromatic_chord(key: Key, chord: Chord) -> bool {
    let has_triad = |degree: i32| {
        key.is_scale_tone(degree)
            && degree != key.tonic
            && [Quality::Major, Quality::Minor]
                .iter()
                .any(|&q| Chord::new(degree, q).members().all(|member| key.is_scale_tone(member)))
    };
    let other = Key::new(key.tonic, if key.mode == Mode::Major { Mode::Minor } else { Mode::Major });
    let borrowed = chord.members().all(|member| other.is_scale_tone(member));
    let applied = match chord.quality {
        Quality::Major => has_triad(chord.root - 1),
        Quality::Diminished => has_triad(chord.root - 5),
        _ => false,
    };
    let neapolitan = chord.quality == Quality::Major && chord.root == key.tonic - 5;
    borrowed || applied || neapolitan
}

/// How many notes of its line a chromatic tone at the opening may go on for before it reaches the note of the
/// key's scale a half step from it: an arpeggiated texture may reach it only at its third note, as the seventh G♭ of
/// a diminished seventh chord over C goes G♭–E♭–D♭–F in the left hand of Emilie Mayer's op. 7/1, m. 1.
const FOLLOWERS: usize = 3;

/// Reports whether the notes sounding in the slice state the tonic triad `chord`, so that a sign heard there is heard
/// in the notes and not only in one history's reading of them (docs/design/listener-state.md, "The key at the
/// opening"): the lowest note is a member of the triad, and for a cadence its root, since a cadence's final tonic
/// "appears as a consonant triad in root position", a requirement that "must completely obtain" (Caplin 2024,
/// p. 62), and harmonies over a pedal have their bass notes "replaced by the pedal" (Caplin 2024, list of symbols);
/// no other major or minor triad sounds whole among the notes; and a major triad does not sound with its minor
/// seventh, which makes it a dominant seventh, as I7 is V7/IV (Kostka, Payne and Almén 2023, p. 256). Other notes
/// outside the triad, such as a suspension or an appoggiatura over it (pp. 198, 211), leave it stated.
pub fn states_tonic(chord: Chord, slice: &Slice, root_position: bool) -> bool {
    let sounds = |tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let is_member = |tpc| chord.members().any(|member| member == tpc);
    let Some(lowest) = slice.bass().map(|note| note.tpc) else { return false };
    let in_bass = if root_position { lowest == chord.root } else { is_member(lowest) };
    let with_seventh = chord.quality == Quality::Major && sounds(chord.root - 2);
    let triads = [Quality::Major.template(), Quality::Minor.template()];
    let states_other =
        |root: i32| root != chord.root && triads.iter().any(|t| t.iter().all(|&i| sounds(root + i)));
    in_bass && !with_seventh && !slice.notes.iter().any(|note| states_other(note.tpc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;

    fn triad(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    #[test]
    fn a_major_triad_over_another_bass_states_no_tonic() {
        // Monteverdi, madrigal 4/11, m. 2.1: A-C-E struck over the A of the first bar.
        let slice = slice_of(0.0, &[("A", 57), ("C", 72), ("E", 76)]);
        assert!(!states_tonic(triad("C", Quality::Major), &slice, false));
    }

    #[test]
    fn a_triad_beside_a_whole_other_triad_states_no_tonic() {
        // Reger, modulation 19, m. 1.2: F-Ab-Db is D-flat major, not F minor.
        let slice = slice_of(0.0, &[("F", 53), ("Ab", 56), ("F", 65), ("Db", 73)]);
        assert!(!states_tonic(triad("F", Quality::Minor), &slice, false));
    }

    #[test]
    fn a_major_triad_with_its_minor_seventh_states_no_tonic() {
        let slice = slice_of(0.0, &[("F", 53), ("A", 57), ("C", 60), ("Eb", 63)]);
        assert!(!states_tonic(triad("F", Quality::Major), &slice, false));
    }

    #[test]
    fn a_suspension_over_a_tonic_in_root_position_leaves_it_stated() {
        let slice = slice_of(0.0, &[("C", 48), ("G", 55), ("C", 60), ("F", 65)]);
        assert!(states_tonic(triad("C", Quality::Major), &slice, true));
    }

    #[test]
    fn a_cadence_tonic_over_its_fifth_is_not_in_root_position() {
        let slice = slice_of(0.0, &[("G", 43), ("C", 60), ("Eb", 63)]);
        assert!(!states_tonic(triad("C", Quality::Minor), &slice, true));
    }
}
