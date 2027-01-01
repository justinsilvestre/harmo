//! The six-fours at a moment that stand in one of the uses in which common-practice music has them, which `SIX_FOUR` does
//! not list later: over a bass that stays from a triad in root position on it (pedal), and delaying the dominant on its
//! bass (cadential) (Kostka, Payne and Almén 2023, pp. 135–136 and 139–140).

use crate::engine::listened::unrecorded;
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::key::sign::slices_over_bass;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;

/// The major and minor triads that are six-fours in a recognised use at a moment, each by the pitch class of its root.
#[derive(Clone, Default)]
pub struct SixFours {
    pub pedal: Vec<(u8, Quality)>,
    pub cadential: Vec<(u8, Quality)>,
    /// The lowest note of the beat so far. A higher note of a broken chord is the lowest for a moment, but not the bass.
    pub bass: Option<u8>,
}

impl SixFours {
    /// Those at slice `now`, given the slices heard.
    pub fn at(slices: &[Slice], now: usize) -> SixFours {
        let onset = unit(slices, now, BEAT_LEVEL).window().0;
        let bass = slices[onset..=now].iter().filter_map(Slice::bass).min_by_key(|bass| bass.midi);
        SixFours {
            pedal: pedal(&slices[..=now]),
            cadential: all_cadential(slices, now),
            bass: bass.map(|bass| pitch_class(bass.tpc)),
        }
    }
}

/// Reports whether the six-four on a root at slice `now` is cadential, so that it belongs to the dominant on its bass.
pub fn is_cadential_on(root: Tpc, slices: &[Slice], now: usize) -> bool {
    all_cadential(slices, now).iter().any(|&(of_six_four, _)| of_six_four == pitch_class(root))
}

/// Cadential six-fours, each by the pitch class of its root and its quality.
pub type CadentialOn = Vec<(u8, Quality)>;

/// The cadential six-fours at slice `now`, by which `is_cadential_on` decides.
pub fn cadential_at(slices: &[Slice], now: usize) -> CadentialOn {
    all_cadential(slices, now)
}

/// Reports whether a beat from the one of slice `now` up to before slice `end` states the dominant on the bass `fifth`: its
/// third sounds over that bass, and neither the fourth nor the sixth of the six-four does.
pub fn states_dominant_on(fifth: Tpc, slices: &[Slice], (now, end): (usize, usize)) -> bool {
    let mut at = now;
    while at < end {
        let Some(beat) = Beat::at(slices, at) else {
            at += 1;
            continue;
        };
        let has_six_four = beat.holds(5) || beat.holds(8) || beat.holds(9);
        if beat.bass == pitch_class(fifth) && beat.holds(4) && !has_six_four {
            return true;
        }
        at = beat.end;
    }
    false
}

/// The qualities a six-four has with each sixth above its bass, in semitones; its root lies a perfect fourth above.
const SIXTHS: [(Quality, u8); 2] = [(Quality::Major, 9), (Quality::Minor, 8)];

fn lowest(slice: &Slice) -> Option<u8> {
    slice.bass().map(|bass| pitch_class(bass.tpc))
}

/// The pitch classes sounding in the slices, as a bit set.
fn present(slices: &[Slice]) -> u16 {
    slices.iter().flat_map(|slice| &slice.notes).fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// The triads over the note that sounds lowest at `now` whose root and third sound in its beat.
fn sounding(slices: &[Slice], now: usize) -> Vec<(u8, Quality)> {
    let Some(bass) = lowest(&slices[now]) else { return vec![] };
    let (onset, end) = unit(slices, now, BEAT_LEVEL).window();
    let notes = present(&slices[onset..end.max(now + 1)]);
    let sounds = |semitones: u8| notes & 1 << ((bass + semitones) % 12) != 0;
    let whole = SIXTHS.into_iter().filter(|&(_, sixth)| sounds(5) && sounds(sixth));
    whole.map(|(quality, _)| ((bass + 5) % 12, quality)).collect()
}

/// The six-fours that delay the dominant on their bass, the bass staying until it comes: "the resolution of the I⁶₄ to V
/// (or V⁷) usually sees scale degrees 1̂ and 3̂ moving down by step to 7̂ and 2̂", and the six-four comes "either on a
/// stronger beat than the V ... or on a stronger portion of the beat", or in triple metre on one as weak (Kostka, Payne
/// and Almén 2023, pp. 135–136). The dominant has come where the leading tone, a major third above the bass, sounds and
/// neither the fourth nor the sixth does.
fn cadential(slices: &[Slice], now: usize) -> Vec<(u8, Quality)> {
    let Some(bass) = slices[now].bass().map(|bass| bass.tpc) else { return vec![] };
    let above = |semitones: u8| 1u16 << ((pitch_class(bass) + semitones) % 12);
    let notes = |at: usize| present(&slices[at..=at]);
    let delays_dominant = |&(_, quality): &(u8, Quality)| {
        let sixth = if quality == Quality::Major { above(9) } else { above(8) };
        let is_delaying = |at: usize| notes(at) & above(4) == 0;
        let held = |at: &usize| {
            lowest(&slices[*at]) == Some(pitch_class(bass))
                && notes(*at) & (above(5) | sixth) != 0
                && is_delaying(*at)
        };
        let level = (0..=now).rev().take_while(held).map(|at| slices[at].metric_level).max();
        let dominant = unrecorded(|| slices_over_bass(bass, slices, now).find(|&at| !is_delaying(at)));
        dominant.is_some_and(|at| {
            notes(at) & (above(5) | sixth) == 0 && level.is_some_and(|level| slices[at].metric_level <= level)
        })
    };
    sounding(slices, now).into_iter().filter(delays_dominant).collect()
}

/// The cadential six-fours at slice `now`, their notes sounding together over the bass or broken, one after another above it.
fn all_cadential(slices: &[Slice], now: usize) -> Vec<(u8, Quality)> {
    let mut found = cadential(slices, now);
    let broken = broken_cadential(slices, now).filter(|broken| !found.contains(broken));
    found.extend(broken);
    found
}

/// The cadential six-four that `cadential` finds, where an accompaniment breaks it and the dominant so that the bass sounds
/// alone at the start of each beat: the other notes of a broken chord are "simply filling in the chords" above that bass
/// (Kostka, Payne and Almén 2023, p. 115). Each beat has its lowest note at its onset and is heard whole.
fn broken_cadential(slices: &[Slice], now: usize) -> Option<(u8, Quality)> {
    let first = Beat::at(slices, now)?;
    // Over a held dominant, a scale passes through the fourth and the sixth too, so the beat holds the six-four's notes only.
    let is_of = |sixth: u8| (0..12).all(|above| first.holds(above) == [0, 5, sixth].contains(&above));
    let quality = SIXTHS.into_iter().find(|&(_, sixth)| is_of(sixth));
    let (quality, sixth) = quality?;
    let is_six_four = |beat: &Beat| (beat.holds(5) || beat.holds(sixth)) && !beat.holds(4);
    let mut level = first.level;
    let mut start = first.onset;
    while let Some(before) = start.checked_sub(1).and_then(|at| Beat::at(slices, at)) {
        if before.bass != first.bass || !is_six_four(&before) {
            break;
        }
        (level, start) = (level.max(before.level), before.onset);
    }
    let mut end = first.end;
    while end < slices.len() {
        let next = unrecorded(|| Beat::at(slices, end)).filter(|next| next.bass == first.bass)?;
        if !is_six_four(&next) {
            let is_dominant = next.holds(4) && !next.holds(5) && !next.holds(sixth);
            return (is_dominant && next.level <= level).then_some(((first.bass + 5) % 12, quality));
        }
        end = next.end;
    }
    None
}

/// A beat whose bass is struck or held at its onset, with nothing below it until the next beat.
struct Beat {
    onset: usize,
    end: usize,
    level: u8,
    bass: u8,
    notes: u16,
}

impl Beat {
    fn at(slices: &[Slice], at: usize) -> Option<Beat> {
        let beat = unit(slices, at, BEAT_LEVEL);
        // A bar shorter than its metre is measured from its end, so that a beat found by levels may run across its barline.
        let is_in_bar = |&slice: &usize| slices[slice].measure == slices[at].measure;
        let onset = (beat.onset..=at).find(is_in_bar)?;
        let end = (at + 1..beat.end).find(|slice| !is_in_bar(slice)).unwrap_or(beat.end.max(at + 1));
        let bass = slices[onset].bass()?;
        let is_lowest = slices[onset..end].iter().filter_map(Slice::bass).all(|low| low.midi >= bass.midi);
        let notes = present(&slices[onset..end]);
        is_lowest.then_some(Beat { onset, end, level: beat.level, bass: pitch_class(bass.tpc), notes })
    }

    /// Reports whether a note so many semitones above the bass sounds in the beat.
    fn holds(&self, semitones: u8) -> bool {
        self.notes & 1 << ((self.bass + semitones) % 12) != 0
    }
}

/// The major and minor triads, by the pitch class of their root, that are pedal six-fours at the last of the slices,
/// each over its fifth: that fifth sounds lowest there and at the onset of its beat, the triad's root and third sound
/// in the beat so far, and the beats before, those that sound the six-four too passed over, lead back to one that
/// sounds a third and a fifth above the same bass.
fn pedal(slices: &[Slice]) -> Vec<(u8, Quality)> {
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
    SIXTHS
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

    /// Slices of the metric levels given, each sounding the notes given, the first in the bass, between C3 and B3, and
    /// each other an octave higher than the one before.
    fn slices(music: &[(u8, &[&str])]) -> Vec<Slice> {
        let midi = |tpc, voice| 48 + i32::from(pitch_class(tpc)) + 12 * voice as i32;
        let tpc = |name: &str| tpc_from_name(name).expect("a note name");
        let note = |(voice, name): (usize, &&str)| SliceNote {
            tpc: tpc(name),
            midi: midi(tpc(name), voice),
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
        pedal(&slices(music))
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

    /// How many cadential six-fours there are at the first slice.
    fn found(music: &[(u8, &[&str])]) -> usize {
        cadential(&slices(music), 0).len()
    }

    const FIVE: &[&str] = &["G", "B", "D"];
    const ONE_SIX_FOUR: &[&str] = &["G", "C", "E"];

    /// G, C and E, then G, B and D: I⁶₄ in C delays V, also where another beat of it comes between, where V comes on a beat as
    /// weak, as the third of a bar of three, and at the moment the six-four's root and third sound one after the other.
    #[test]
    fn a_six_four_that_resolves_to_the_dominant_on_its_bass_is_cadential() {
        for music in [
            &[(4, ONE_SIX_FOUR), (2, FIVE)][..],
            &[(4, ONE_SIX_FOUR), (2, &["G", "E"]), (3, FIVE)],
            &[(2, ONE_SIX_FOUR), (2, FIVE)],
            &[(4, &["G", "C"]), (1, &["G", "E"]), (2, FIVE)],
        ] {
            assert_eq!(found(music), 1, "{music:?}");
        }
        assert_eq!(cadential(&slices(&[(4, ONE_SIX_FOUR), (2, FIVE)]), 0), [(0, Quality::Major)]);
    }

    /// B, then E, G♯ and B above it, then B an octave lower and D♯: I⁶₄ and V in E broken in the accompaniment, at each note of the
    /// first beat, as in Louise Reichardt's "Nach Sevilla", m. 19. Not where the second beat has a bass of its own.
    #[test]
    fn a_broken_six_four_that_resolves_to_the_broken_dominant_is_cadential() {
        let broken = |bass: &'static [&'static str]| {
            slices(&[(4, &["C"]), (1, &["F", "A"]), (2, bass), (1, &["E", "G"]), (4, &["F"])])
        };
        for now in [0, 1] {
            assert_eq!(all_cadential(&broken(&["C"]), now), [(5, Quality::Major)], "at {now}");
            assert!(all_cadential(&broken(&["D"]), now).is_empty(), "at {now}");
        }
    }

    /// Not cadential: before the dominant is heard, where the bass moves first, where the dominant comes on a stronger beat, or
    /// where only the fourth sounds, as a suspension in V.
    #[test]
    fn a_six_four_that_does_not_delay_the_dominant_on_its_bass_is_not_cadential() {
        for music in [
            &[(4, ONE_SIX_FOUR)][..],
            &[(4, ONE_SIX_FOUR), (2, &["F", "A", "C"]), (3, FIVE)],
            &[(2, ONE_SIX_FOUR), (4, FIVE)],
            &[(4, &["G", "C", "D"]), (2, FIVE)],
        ] {
            assert_eq!(found(music), 0, "{music:?}");
        }
    }
}
