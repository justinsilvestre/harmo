//! The bass of a broken chord (decisions 52, 53 and 55 of docs/design/listener-state.md). When the bass moves through the notes
//! of one chord, the note that leads the arpeggiation is "the primary bass note" and the next only gives "the bass some
//! variety", and the other notes of a left hand's figure "are not part of the bass line" (Kostka, Payne and Almén 2023,
//! p. 115); which note is the real bass depends on "metric placement, duration, and register" (p. 134). So while the chord
//! lasts it is offered over the note that led it, though that note no longer sounds, and a note that its figure only touches
//! makes no inversion.

use crate::offers::evidence::notes::{BassHeard, NotesFound, identifying_members, members_sounding};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::every_note_resolves;
use crate::rules::chord::sounding;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use std::cell::OnceCell;

/// The place of a chord's fifth among its members, counted from its root.
pub(super) const FIFTH: usize = 2;

/// The metric level of a beat (`score::meter`).
const BEAT: u8 = 2;

/// An octave, in semitones.
const OCTAVE: i32 = 12;

/// A member of a chord sounding lowest in a slice.
pub(super) struct Lowest {
    pub note: HeardNote,
    pub midi: i32,
    /// The metric level at which it was struck, if it was struck there.
    pub struck_at: Option<u8>,
    /// Whether it was struck there with no other pitch, while the notes sounding did not state the whole chord.
    is_alone: bool,
}

/// The members of a chord that have sounded lowest, slice by slice, since the music last left the chord.
pub struct Basses {
    basses: Vec<Lowest>,
    /// Over what bass the chord is led, and by which notes, once asked for (`Basses::led`).
    pub(super) leading: OnceCell<Option<(BassHeard, NotesFound)>>,
}

impl Basses {
    /// Returns the basses of a chord held since slice `start`, up to slice `now`. `slices` are those heard by the report
    /// point.
    pub fn of(slices: &[Slice], now: usize, chord: Chord, start: usize) -> Basses {
        let mut from = start;
        let mut strongest: Option<(u8, Tpc)> = None;
        for at in start..=now {
            if leaves(slices, chord, at, strongest) {
                (from, strongest) = (at + 1, None);
                continue;
            }
            let struck = slices[at].bass().filter(|note| note.attacked && is_member(chord, note.tpc));
            let level = slices[at].metric_level;
            if let Some(bass) = struck
                && strongest.is_none_or(|(highest, _)| level >= highest)
            {
                strongest = Some((level, bass.tpc));
            }
        }
        let basses = (from..=now).filter_map(|at| lowest(slices, at, chord)).collect();
        Basses { basses, leading: OnceCell::new() }
    }

    /// The basses, slice by slice.
    pub(super) fn iter(&self) -> impl Iterator<Item = &Lowest> {
        self.basses.iter()
    }

    /// Returns the notes by which the chord is still heard at the moment over `bass`, a note that need not sound there any more,
    /// if it is: that note where it last sounded lowest, and where it was struck on the strongest beat and lay lowest (`NotesFound::also`). It is
    /// the lowest bass the chord has had, struck on as strong a beat as any other. The root, third and any seventh have sounded
    /// since it last sounded lowest, every note of the moment belongs to the chord, and those notes state no whole chord.
    /// Where they do, `led` tells whether the earlier bass still leads.
    pub fn still_heard(&self, slices: &[Slice], now: usize, chord: Chord, bass: Tpc) -> Option<NotesFound> {
        let notes = &slices[now].notes;
        let last = self.over(bass).next_back()?.note;
        let strongest = self.over(bass).max_by_key(|lowest| lowest.struck_at)?;
        let is_heard = self.is_lowest(bass)
            && Some(strongest.struck_at) == self.basses.iter().map(|lowest| lowest.struck_at).max()
            && sounding::holds_every_note(notes, chord)
            && !sounding::state_a_whole_chord(notes);
        if !is_heard {
            return None;
        }
        let members = identifying_members(slices, (last.slice(), now), chord).ok()?;
        Some(NotesFound {
            bass: last,
            members,
            also: HeardNotes::found([strongest.note, self.lowest()?.note].into_iter()),
        })
    }

    /// Returns the notes by which the chord is still heard over `bass` under a line that goes on alone, in one part or in octaves, if
    /// it is, with the line's note at the moment (`NotesFound::also`): the
    /// last notes that sounded together stated the whole chord over that bass, the line has gone on from them without a rest
    /// and not gone below that bass, and the music has not left the chord since.
    pub fn heard_under_a_line(
        &self,
        slices: &[Slice],
        now: usize,
        chord: Chord,
        bass: Tpc,
    ) -> Option<NotesFound> {
        let last = (0..now).rev().find(|&at| !slices[at].is_single_line())?;
        let lowest = self.over(bass).find(|lowest| lowest.note.slice() == last)?;
        let notes = &slices[last].notes;
        let mut line = slices[last + 1..=now].iter().filter_map(Slice::bass);
        let is_heard = slices[now].is_single_line()
            && line.all(|note| note.midi >= notes[0].midi)
            && sounding::holds_every_note(notes, chord)
            && sounding::state_a_whole_chord(notes);
        if !is_heard {
            return None;
        }
        identifying_members(slices, (last, last), chord).ok()?;
        let members = members_sounding(slices, (last, last), chord);
        Some(NotesFound {
            bass: lowest.note,
            members,
            also: HeardNotes::found(HeardNote::lowest(slices, now).into_iter()),
        })
    }

    /// Returns the note of a figure that gives the chord the bass `bass`, if that is all it is, with the lowest bass that the chord
    /// has had: it has only been struck alone,
    /// off the beat, and the chord has had a lower bass. A note set apart as the bass (`is_set_apart`) is no figure's note.
    pub fn figure_note(&self, bass: Tpc) -> Option<(HeardNote, HeardNote)> {
        let is_touched =
            |lowest: &Lowest| lowest.struck_at.is_none_or(|level| level < BEAT && lowest.is_alone);
        let struck = self.over(bass).rfind(|lowest| lowest.struck_at.is_some())?;
        let lowest = self.lowest()?.note;
        let is_only_touched = self.over(bass).all(is_touched) && !self.is_set_apart(bass);
        (!self.is_lowest(bass) && is_only_touched).then_some((struck.note, lowest))
    }

    /// Reports whether `bass` was struck and the chord's next lowest note lay more than an octave above it. Only the bass lies so
    /// far from its neighbor: the parts above it keep "within an octave of each other" (Kostka, Payne and Almén 2023, p. 72).
    fn is_set_apart(&self, bass: Tpc) -> bool {
        self.basses.windows(2).any(|pair| {
            pair[0].struck_at.is_some()
                && pitch_class(pair[0].note.tpc()) == pitch_class(bass)
                && pair[1].midi - pair[0].midi > OCTAVE
        })
    }

    /// Reports whether the lowest bass the chord has had is a note of the pitch class of `bass`.
    pub fn is_lowest(&self, bass: Tpc) -> bool {
        self.lowest().is_some_and(|lowest| pitch_class(lowest.note.tpc()) == pitch_class(bass))
    }

    fn lowest(&self) -> Option<&Lowest> {
        self.basses.iter().min_by_key(|lowest| lowest.midi)
    }

    fn over(&self, bass: Tpc) -> impl DoubleEndedIterator<Item = &Lowest> {
        self.basses.iter().filter(move |lowest| pitch_class(lowest.note.tpc()) == pitch_class(bass))
    }
}

/// Reports whether the music leaves the chord at slice `at`: a note outside it is struck that does not go on by step to a member
/// of it (`every_note_resolves`), or that sounds with notes that state another chord whole. That other chord may also go by within
/// this one, on a weaker beat than the bass of this chord struck on the strongest, `strongest`, and over the same bass, as at
/// a pedal six-four (Kostka, Payne and Almén 2023, pp. 139–140). There it is the six-four that goes by, so a chord over its own
/// fifth or seventh gives way to the other instead, as a cadential six-four does to the dominant. Nor does the music leave the chord
/// where only a passing or neighbor note is struck between the beats and members of the chord are held under it: what they make
/// together is no chord of its own. "In identifying the underlying harmony, these embellishing tones may be ignored" (Burstein and
/// Straus 2016, p. 128).
pub(super) fn leaves(slices: &[Slice], chord: Chord, at: usize, strongest: Option<(u8, Tpc)>) -> bool {
    let slice = &slices[at];
    let goes_by = || {
        let is_same = |tpc| slice.bass().is_some_and(|bass| pitch_class(bass.tpc) == pitch_class(tpc));
        strongest.is_some_and(|(level, bass)| {
            slice.metric_level < level && is_same(bass) && !is_unstable_over(chord, bass)
        })
    };
    // A note struck between the beats over held members of the chord is a nonchord tone.
    let only_embellishes = || {
        slice.metric_level < BEAT
            && !slice.notes.iter().any(|note| note.attacked && is_member(chord, note.tpc))
    };
    slice.notes.iter().any(|note| note.attacked && !is_member(chord, note.tpc))
        && (sounding::state_a_whole_chord(&slice.notes) && !goes_by() && !only_embellishes()
            || !every_note_resolves(slices, chord, slices.len() - 1, at))
}

/// Reports whether the chord is unstable over `bass`: that is its fifth or its seventh.
pub(super) fn is_unstable_over(chord: Chord, bass: Tpc) -> bool {
    chord.member_index_enharmonic(bass).is_some_and(|member| member >= FIFTH)
}

pub(super) fn is_member(chord: Chord, tpc: Tpc) -> bool {
    chord.member_index_enharmonic(tpc).is_some()
}

/// Returns the lowest note of slice `at`, where it is a member of the chord.
pub(super) fn lowest(slices: &[Slice], at: usize, chord: Chord) -> Option<Lowest> {
    let slice = &slices[at];
    let note = *slice.bass().filter(|note| is_member(chord, note.tpc))?;
    let mut struck = slice.notes.iter().filter(|other| other.attacked);
    let is_alone = struck.all(|other| pitch_class(other.tpc) == pitch_class(note.tpc))
        && !sounding::state(&slice.notes, chord);
    let struck_at = note.attacked.then_some(slice.metric_level);
    Some(Lowest { note: HeardNote::lowest(slices, at)?, midi: note.midi, struck_at, is_alone })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::Quality;

    /// Returns slices an eighth note long from a downbeat of 4/4, each with the notes struck there, lowest first, as names
    /// and MIDI numbers.
    pub fn slices(specs: &[&[(&str, i32)]]) -> Vec<Slice> {
        let note = |(voice, &(name, midi)): (usize, &(&str, i32))| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: voice as u16,
            melody: false,
        };
        let slice = |(at, notes): (usize, &&[(&str, i32)])| Slice {
            start: at as f64 / 2.0,
            duration: 0.5,
            notes: notes.iter().enumerate().map(note).collect(),
            measure: 0,
            metric_level: [4, 1, 2, 1, 3, 1, 2, 1][at % 8],
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        specs.iter().enumerate().map(slice).collect()
    }

    /// For the last slice, whether C major is still heard over the note named, and whether that note is only a figure's.
    fn in_c_major(specs: &[&[(&str, i32)]], bass: &str) -> (bool, bool) {
        let (slices, now) = (slices(specs), specs.len() - 1);
        let (chord, bass) =
            (Chord::new(tpc_from_name("C").unwrap(), Quality::Major), tpc_from_name(bass).unwrap());
        let basses = Basses::of(&slices, now, chord, 0);
        (basses.still_heard(&slices, now, chord, bass).is_some(), basses.figure_note(bass).is_some())
    }

    #[test]
    fn a_broken_chord_keeps_the_bass_that_led_it() {
        let arpeggio: [&[(&str, i32)]; 4] = [&[("C", 48)], &[("E", 52)], &[("G", 55)], &[("E", 52)]];
        assert_eq!(in_c_major(&arpeggio, "C"), (true, false));
        assert_eq!(in_c_major(&arpeggio, "E"), (false, true));
    }

    #[test]
    fn a_note_more_than_an_octave_below_the_next_is_a_bass() {
        let upbeat = |above: i32| -> (bool, bool) {
            in_c_major(&[&[("C", 36)], &[("G", 43)], &[("E", above)], &[("C", above + 8)]], "G")
        };
        assert!(upbeat(52).1, "where the figure goes on close above it");
        assert!(!upbeat(64).1, "where the other notes lie far above it");
    }

    #[test]
    fn a_note_struck_on_a_beat_makes_an_inversion() {
        let steps: [&[(&str, i32)]; 3] = [&[("C", 48)], &[("G", 55)], &[("E", 52)]];
        assert_eq!(in_c_major(&steps, "E"), (false, false));
    }

    #[test]
    fn a_note_under_a_whole_chord_makes_an_inversion_off_the_beat() {
        let chords: [&[(&str, i32)]; 2] = [&[("C", 48), ("G", 67)], &[("E", 52), ("G", 67), ("C", 72)]];
        assert_eq!(in_c_major(&chords, "E"), (false, false));
        assert!(!in_c_major(&chords, "C").0);
    }

    #[test]
    fn a_note_outside_the_chord_that_leaps_ends_its_bass() {
        let left: [&[(&str, i32)]; 4] = [&[("C", 48)], &[("A", 57)], &[("E", 52)], &[("G", 55)]];
        assert!(!in_c_major(&left, "C").0);
    }

    #[test]
    fn a_passing_note_does_not_end_the_bass() {
        let run: [&[(&str, i32)]; 4] = [&[("C", 48)], &[("E", 64)], &[("F", 65)], &[("E", 64)]];
        assert!(in_c_major(&run, "C").0);
    }

    #[test]
    fn a_six_four_does_not_outlast_the_dominant_on_its_bass() {
        let six_four: &[(&str, i32)] = &[("G", 43), ("C", 60), ("E", 64)];
        let dominant: &[(&str, i32)] = &[("G", 43), ("B", 59), ("D", 62), ("F", 65)];
        assert!(!in_c_major(&[six_four, dominant, &[("C", 48), ("E", 64)]], "G").0);
    }

    /// Whether C major over E is still heard at the last slice under a line that goes on alone.
    fn is_under_line(specs: &[&[(&str, i32)]]) -> bool {
        let (slices, now) = (slices(specs), specs.len() - 1);
        let (chord, bass) =
            (Chord::new(tpc_from_name("C").unwrap(), Quality::Major), tpc_from_name("E").unwrap());
        Basses::of(&slices, now, chord, 0).heard_under_a_line(&slices, now, chord, bass).is_some()
    }

    #[test]
    fn a_chord_is_still_heard_over_its_bass_under_a_line_alone() {
        let whole: &[(&str, i32)] = &[("E", 52), ("G", 55), ("C", 72)];
        assert!(is_under_line(&[whole, &[("D", 74)], &[("C", 72)]]));
        assert!(!is_under_line(&[whole, &[], &[("G", 67)]]), "where a rest comes before the line");
        assert!(!is_under_line(&[whole, &[("C", 48)]]), "where the line goes below its bass");
        assert!(
            !is_under_line(&[whole, &[("A", 69)], &[("C", 72)]]),
            "once the line leaps from a note outside the chord"
        );
        assert!(
            !is_under_line(&[&[("E", 52), ("G", 67)], &[("C", 72)]]),
            "where the notes together left it incomplete"
        );
        assert!(
            !is_under_line(&[whole, &[("G", 67), ("C", 72)]]),
            "where another note sounds under the line"
        );
    }
}
