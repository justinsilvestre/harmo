//! The pedal six-fours at a moment, which `SIX_FOUR` does not list later: a six-four over a bass that stays from a
//! triad in root position on it, whose third and fifth move up by step and back (Kostka, Payne and Almén 2023,
//! pp. 139–140).

use super::unit;
use crate::offers::added::figure::BEAT_LEVEL;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;

fn lowest(slice: &Slice) -> Option<u8> {
    slice.bass().map(|bass| pitch_class(bass.tpc))
}

/// The pitch classes sounding in the slices, as a bit set.
fn present(slices: &[Slice]) -> u16 {
    slices.iter().flat_map(|slice| &slice.notes).fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// The major and minor triads, by the pitch class of their root, that are pedal six-fours at the last of the slices,
/// each over its fifth: that fifth sounds lowest there and at the onset of its beat, the triad's root and third sound
/// in the beat so far, and the beats before, those that sound the six-four too passed over, lead back to one that
/// sounds a third and a fifth above the same bass.
pub(super) fn pedal_six_fours(slices: &[Slice]) -> Vec<(u8, Quality)> {
    let Some(now) = slices.len().checked_sub(1) else { return vec![] };
    let onset = unit(slices, now, BEAT_LEVEL).onset;
    let Some(bass) = lowest(&slices[now]).filter(|&bass| lowest(&slices[onset]) == Some(bass)) else {
        return vec![];
    };
    let above = |semitones: u8| 1u16 << ((bass + semitones) % 12);
    let is_pedal = |six_four: u16| {
        let sounds_six_four = |notes: u16| notes & six_four == six_four;
        if !sounds_six_four(present(&slices[onset..])) {
            return false;
        }
        let mut start = onset;
        while start > 0 {
            let (before, end) = unit(slices, start - 1, BEAT_LEVEL).window();
            let beat = &slices[before..end];
            if beat.iter().find_map(lowest) != Some(bass) {
                return false;
            }
            let notes = present(beat);
            if notes & above(7) != 0 && notes & (above(3) | above(4)) != 0 {
                return true;
            }
            if !sounds_six_four(notes) {
                return false;
            }
            start = before;
        }
        false
    };
    // The root lies a fourth above the bass, the third a major or a minor sixth.
    [(Quality::Major, 9), (Quality::Minor, 8)]
        .into_iter()
        .filter(|&(_, third)| is_pedal(above(5) | above(third)))
        .map(|(quality, _)| ((bass + 5) % 12, quality))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    /// Slices of the metric levels given, each sounding the notes given, the first in the bass.
    fn slices(music: &[(u8, &[&str])]) -> Vec<Slice> {
        let note = |(voice, name): (usize, &&str)| SliceNote {
            tpc: tpc_from_name(name).expect("a note name"),
            midi: 48 + voice as i32,
            attacked: true,
            onset_level: 1,
            part: 0,
            voice: voice as u16,
            melody: false,
        };
        music
            .iter()
            .enumerate()
            .map(|(index, &(metric_level, names))| Slice {
                start: index as f64,
                duration: 1.0,
                notes: names.iter().enumerate().map(note).collect(),
                measure: 0,
                metric_level,
                phrase: 0,
                key_signature: None,
                replaces_ending: None,
                crossed: vec![],
            })
            .collect()
    }

    const TRIAD: &[&str] = &["C", "E", "G"];
    const SIX_FOUR: &[&str] = &["C", "F", "A"];

    fn pedals(music: &[(u8, &[&str])]) -> Vec<(u8, Quality)> {
        pedal_six_fours(&slices(music))
    }

    /// C, E and G, then C, F and A: IV⁶₄ in C over the tonic that stays in the bass, also where it goes on for a second
    /// beat, and where its root and third sound one after the other; in F minor, with A♭.
    #[test]
    fn a_six_four_over_a_bass_that_stays_from_its_triad_is_a_pedal_one() {
        let four = vec![(5, Quality::Major)];
        assert_eq!(pedals(&[(4, TRIAD), (2, SIX_FOUR)]), four);
        assert_eq!(pedals(&[(4, TRIAD), (2, SIX_FOUR), (3, SIX_FOUR)]), four);
        assert_eq!(pedals(&[(4, TRIAD), (2, &["C", "F"]), (1, &["C", "A"])]), four);
        assert_eq!(pedals(&[(4, &["C", "Eb", "G"]), (2, &["C", "F", "Ab"])]), [(5, Quality::Minor)]);
    }

    /// No pedal six-four: at the start of the music, after a chord over another bass, after a bare octave, where the
    /// bass moves within the beat, or where the six-four's root or third does not sound, as in Bach's chorale 293,
    /// m. 11, where D, G, D and A sound after a chord over D: V in G with a fourth that moves to its third.
    #[test]
    fn a_six_four_without_its_triad_before_or_its_own_notes_is_not_a_pedal_one() {
        for music in [
            &[(4, SIX_FOUR)][..],
            &[(4, SIX_FOUR), (2, SIX_FOUR)],
            &[(4, &["B", "D", "G"]), (2, SIX_FOUR)],
            &[(4, &["C", "C"]), (2, SIX_FOUR)],
            &[(4, TRIAD), (2, &["F", "A"]), (1, SIX_FOUR)],
            &[(4, TRIAD), (2, SIX_FOUR), (1, &["F", "A"])],
            &[(4, &["D", "F#", "A"]), (2, &["D", "G", "D", "A"])],
        ] {
            assert!(pedals(music).is_empty(), "{music:?}");
        }
    }
}
