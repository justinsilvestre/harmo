//! The closes heard in each key, by which `KEY_FIT` prefers the key the music last closed in to one closely related to
//! it: a dominant that moves to its tonic, both in root position, the tonic arriving where a segment begins.

use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;

/// The steps of a major key's scale above the tonic, and those of a minor key's harmonic scale: the notes that a key
/// itself uses.
const SCALES: [[u8; 7]; 2] = [[0, 2, 4, 5, 7, 9, 11], [0, 2, 3, 5, 7, 8, 11]];

fn set(tonic: u8, steps: &[u8]) -> u16 {
    steps.iter().fold(0, |set, step| set | 1 << ((tonic + step) % 12))
}

/// The pitch classes a key itself uses, its scale or, in minor, its harmonic scale. `key` as `key_index` numbers it.
pub fn scale(key: usize) -> u16 {
    set((key / 2) as u8, &SCALES[key % 2])
}

/// Whether two different keys are closely related: "if there is a difference of no more than one sharp or flat in their
/// key signatures" (Kostka, Payne and Almén 2023, p. 300).
pub fn are_closely_related(a: usize, b: usize) -> bool {
    // The tonic of the major key with the same signature, counted in fifths.
    let signature = |key: usize| ((key / 2 + if key % 2 == 1 { 3 } else { 0 }) * 7) % 12;
    let apart = (signature(a) + 12 - signature(b)) % 12;
    a != b && apart.min(12 - apart) <= 1
}

/// A close heard in a key.
#[derive(Clone, Copy)]
struct Close {
    /// The slice at which the tonic arrives.
    at: usize,
    /// The pitch classes of the dominant and its tonic.
    notes: u16,
}

/// The last close heard in `key` among the slices, if any: a slice that sounds three or more notes of the key's V⁷, its
/// root and the leading tone among them, over its root, then, with nothing outside the two chords between, one that
/// sounds the tonic triad's root and third and nothing outside it, over its root, at the start of a unit above the
/// beat, where the music arrives: "a tonic triad preceded by some form of V", "with both the V and I in root position"
/// (Kostka, Payne and Almén 2023, p. 145).
fn last_close(slices: &[Slice], present: &[u16], key: usize) -> Option<Close> {
    let (tonic, third) = ((key / 2) as u8, if key % 2 == 1 { 3 } else { 4 });
    let dominant = set(tonic, &[7, 11, 2, 5]);
    let needed = set(tonic, &[7, 11]);
    let triad = set(tonic, &[0, third, 7]);
    let (mut last, mut heard): (Option<Close>, Option<usize>) = (None, None);
    let is_over = |slice: &Slice, step: u8| {
        slice.bass().is_some_and(|bass| pitch_class(bass.tpc) == (tonic + step) % 12)
    };
    for (at, (slice, &notes)) in slices.iter().zip(present).enumerate() {
        if notes & needed == needed && notes & !dominant == 0 && notes.count_ones() >= 3 {
            heard = Some(at);
            continue;
        }
        let Some(before) = heard else { continue };
        let is_tonic = notes & !triad == 0 && notes & set(tonic, &[0, third]) == set(tonic, &[0, third]);
        if is_tonic {
            if is_over(&slices[before], 7) && is_over(slice, 0) && slice.metric_level > BEAT_LEVEL {
                last = Some(Close { at, notes: notes | present[before] });
            }
            heard = None;
        } else if notes & !(dominant | triad) != 0 {
            heard = None;
        }
    }
    last
}

/// The last close heard in each key among the slices, with the pitch classes of each slice.
pub struct Closes<const N: usize> {
    present: Vec<u16>,
    closes: [Option<Close>; N],
}

impl<const N: usize> Closes<N> {
    pub fn of(slices: &[Slice]) -> Closes<N> {
        let present: Vec<u16> = slices
            .iter()
            .map(|slice| slice.notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc)))
            .collect();
        let closes = std::array::from_fn(|key| last_close(slices, &present, key));
        Closes { present, closes }
    }

    /// The key the music last closed in, if it has closed.
    pub fn last(&self) -> Option<usize> {
        let at = |key: usize| self.closes[key].map(|close| close.at);
        (0..N).filter(|&key| at(key).is_some()).max_by_key(|&key| at(key))
    }
}

/// The key each key displaces: `displaced[key]` is the closely related key that fits the music best (`fits`) of those
/// that fit it better than `key` and that the music has left by closing in `key`: a close in `key` with a note foreign
/// to the other key, no close in the other key since, and up to the moment, the last of the slices heard, only notes of `key`,
/// "the consistent use of accidentals that distinguish the second key from the first key" (Kostka, Payne and Almén
/// 2023, p. 299).
pub fn displaced<const N: usize>(heard: &Closes<N>, fits: &[f64; N]) -> [Option<usize>; N] {
    let Closes { present, closes } = heard;
    std::array::from_fn(|key| {
        let close = closes[key]?;
        if present[close.at + 1..].iter().any(|notes| notes & !scale(key) != 0) {
            return None;
        }
        (0..N)
            .filter(|&other| fits[other] > fits[key] && are_closely_related(key, other))
            .filter(|&other| closes[other].is_none_or(|later| later.at < close.at))
            .filter(|&other| close.notes & !scale(other) != 0)
            .max_by(|&a, &b| fits[a].total_cmp(&fits[b]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    /// A slice of a half bar sounding the notes given, the first in the bass.
    fn slice(index: usize, names: &[&str]) -> Slice {
        let note = |(voice, name): (usize, &&str)| SliceNote {
            tpc: tpc_from_name(name).expect("a note name"),
            midi: 48 + voice as i32,
            attacked: true,
            onset_level: 1,
            part: 0,
            voice: voice as u16,
            melody: false,
        };
        Slice {
            start: 2.0 * index as f64,
            duration: 2.0,
            notes: names.iter().enumerate().map(note).collect(),
            measure: index / 2,
            metric_level: if index.is_multiple_of(2) { 4 } else { 3 },
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    }

    const E_FLAT: usize = 6;
    const C_MINOR: usize = 1;

    /// The key `key` displaces, hearing the chords given, one to each half bar, where E♭ major fits best.
    fn displaced_by(key: usize, chords: &[&[&str]]) -> Option<usize> {
        let slices: Vec<Slice> = chords.iter().enumerate().map(|(i, names)| slice(i, names)).collect();
        let fits: [f64; 24] = std::array::from_fn(|key| if key == E_FLAT { -10.0 } else { -20.0 });
        displaced(&Closes::of(&slices), &fits)[key]
    }

    /// Schubert, Schwanengesang, no. 7, mm. 149–150: E♭ major, then G⁷ and C minor. The music has closed in C minor,
    /// which comes before its relative major until B♭, a note foreign to it, sounds again.
    #[test]
    fn a_key_the_music_closed_in_displaces_a_closely_related_one() {
        let (e_flat, g7, c): (&[&str], &[&str], &[&str]) =
            (&["Eb", "G", "Bb"], &["G", "B", "D", "F"], &["C", "Eb", "G"]);
        assert_eq!(displaced_by(C_MINOR, &[e_flat, g7, c]), Some(E_FLAT));
        assert_eq!(displaced_by(C_MINOR, &[e_flat, g7, c, &["Ab", "C", "Eb"]]), Some(E_FLAT));
        assert_eq!(displaced_by(C_MINOR, &[e_flat, g7, c, e_flat]), None, "B♭ is foreign to C minor");
        assert_eq!(displaced_by(E_FLAT, &[&["Bb", "D", "F"], e_flat]), None, "no key fits better");
    }

    /// An inverted dominant or tonic makes no close, and neither does one on a weak part of the bar.
    #[test]
    fn a_close_has_both_chords_in_root_position_and_arrives_where_a_segment_begins() {
        let (g7, c): (&[&str], &[&str]) = (&["G", "B", "D", "F"], &["C", "Eb", "G"]);
        assert_eq!(displaced_by(C_MINOR, &[g7, c]), Some(E_FLAT));
        assert_eq!(displaced_by(C_MINOR, &[&["B", "D", "F", "G"], c]), None);
        assert_eq!(displaced_by(C_MINOR, &[g7, &["Eb", "G", "C"]]), None);
        let mut weak = [slice(0, g7), slice(1, c)];
        weak[1].metric_level = BEAT_LEVEL;
        assert!(displaced(&Closes::of(&weak), &[0.0; 24])[C_MINOR].is_none());
        assert!(last_close(&weak, &[0b1000_1010_0100, 0b1000_1001], C_MINOR).is_none());
    }

    /// Keys whose signatures differ by one sharp or flat at most are closely related; parallel keys are not.
    #[test]
    fn closely_related_keys_differ_by_one_accidental_at_most() {
        let c = 0;
        let related: Vec<usize> = (0..24).filter(|&key| are_closely_related(c, key)).collect();
        // D minor, E minor, F major, G major, A minor (Kostka, Payne and Almén 2023, p. 300).
        assert_eq!(related, [5, 9, 10, 14, 19]);
        assert!(!are_closely_related(c, C_MINOR));
    }
}
