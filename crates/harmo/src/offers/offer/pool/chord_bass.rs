//! The bass of a broken chord (decisions 52, 53 and 55 of docs/design/listener-state.md). When the bass moves through the notes
//! of one chord, the note that leads the arpeggiation is "the primary bass note" and the next only gives "the bass some
//! variety", and the other notes of a left hand's figure "are not part of the bass line" (Kostka, Payne and Almén 2023,
//! p. 115); which note is the real bass depends on "metric placement, duration, and register" (p. 134). So while the chord
//! lasts it is offered over the note that led it, though that note no longer sounds, and a note that its figure only touches
//! makes no inversion.

use crate::offers::evidence::notes::{classes_of, identifying_members_sound};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::leads_to_no_member;
use crate::rules::chord::sounding;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// The metric level of a beat (`score::meter`).
const BEAT: u8 = 2;

/// A member of a chord sounding lowest in a slice.
struct Lowest {
    slice: usize,
    note: SliceNote,
    /// The metric level at which it was struck, if it was struck there.
    struck_at: Option<u8>,
    /// Whether it was struck there with no other pitch, while the notes sounding did not state the whole chord.
    is_alone: bool,
}

/// The members of a chord that have sounded lowest, slice by slice, since the music last left the chord.
pub struct Basses(Vec<Lowest>);

impl Basses {
    /// Returns the basses of a chord held since slice `start`, up to slice `now`. `slices` are those heard by the report
    /// point. The music leaves the chord at a slice where
    /// a note outside it is struck that does not go on by step, or by a run of steps, to a member of it
    /// (`leads_to_no_member`), or that sounds with notes that state another chord whole.
    pub fn of(slices: &[Slice], now: usize, chord: Chord, start: usize) -> Basses {
        let leaves = |&at: &usize| {
            let notes = &slices[at].notes;
            let mut outside =
                notes.iter().filter(|note| note.attacked && !is_member(chord, note.tpc)).peekable();
            outside.peek().is_some()
                && (sounding::state_a_whole_chord(notes)
                    || outside.any(|note| leads_to_no_member(slices, chord, (at, note))))
        };
        let from = (start..=now).rev().find(leaves).map_or(start, |at| at + 1);
        Basses((from..=now).filter_map(|at| lowest(&slices[at], at, chord)).collect())
    }

    /// Reports whether the chord is still heard at the moment over `bass`, a note that need not sound there any more: over
    /// the bass that led it (`is_led_by`) or the lowest it has had (`is_lowest_still_heard`).
    pub fn is_still_heard(&self, slices: &[Slice], now: usize, chord: Chord, bass: Tpc) -> bool {
        self.is_led_by(slices, now, chord, bass) || self.is_lowest_still_heard(slices, now, chord, bass)
    }

    /// Reports whether `bass` led the chord and is still its main bass: the chord began over it, and of the basses struck on
    /// the strongest beat it is the lowest. The basses that follow then give the one harmony "some variety" (Kostka, Payne
    /// and Almén 2023, p. 115), also where a whole chord sounds over one of them, since the numeral is not repeated "when
    /// only the inversion changes" (p. 98). The root, third and any seventh have sounded by the moment.
    fn is_led_by(&self, slices: &[Slice], now: usize, chord: Chord, bass: Tpc) -> bool {
        let is_bass = |lowest: &Lowest| pitch_class(lowest.note.tpc) == pitch_class(bass);
        let struck = self.0.iter().filter(|lowest| lowest.struck_at.is_some());
        let main = struck.max_by_key(|lowest| (lowest.struck_at, std::cmp::Reverse(lowest.note.midi)));
        main.is_some_and(is_bass)
            && self.0.first().is_some_and(|first| {
                is_bass(first) && identifying_members_sound(chord, classes_of(slices, (first.slice, now)))
            })
    }

    /// Reports whether `bass` is the lowest bass the chord has had, struck on as strong a beat as any other. The root, third
    /// and any seventh have sounded since it last sounded lowest, every note of the moment belongs to the chord, and those
    /// notes state no whole chord, which would be heard over its own lowest note.
    fn is_lowest_still_heard(&self, slices: &[Slice], now: usize, chord: Chord, bass: Tpc) -> bool {
        let notes = &slices[now].notes;
        let last = self.over(bass).map(|lowest| lowest.slice).next_back();
        self.is_lowest(bass)
            && self.level(bass) == self.0.iter().map(|lowest| lowest.struck_at).max()
            && sounding::holds_every_note(notes, chord)
            && !sounding::state_a_whole_chord(notes)
            && last.is_some_and(|last| identifying_members_sound(chord, classes_of(slices, (last, now))))
    }

    /// Reports whether the chord is still heard over `bass` under a line that goes on alone, in one part or in octaves: the
    /// last notes that sounded together stated the whole chord over that bass, the line has gone on from them without a rest
    /// and not gone below that bass, and the music has not left the chord since.
    pub fn is_heard_under_a_line(&self, slices: &[Slice], now: usize, chord: Chord, bass: Tpc) -> bool {
        let Some(last) = (0..now).rev().find(|&at| !slices[at].is_single_line()) else { return false };
        let notes = &slices[last].notes;
        let mut line = slices[last + 1..=now].iter().filter_map(Slice::bass);
        slices[now].is_single_line()
            && self.over(bass).any(|lowest| lowest.slice == last)
            && line.all(|note| note.midi >= notes[0].midi)
            && sounding::holds_every_note(notes, chord)
            && sounding::state_a_whole_chord(notes)
            && identifying_members_sound(chord, classes_of(slices, (last, last)))
    }

    /// Returns the note of a figure that gives the chord the bass `bass`, if that is all it is: it has only been struck alone,
    /// off the beat, and the chord has had a lower bass.
    pub fn figure_note(&self, bass: Tpc) -> Option<(usize, SliceNote)> {
        let is_touched =
            |lowest: &Lowest| lowest.struck_at.is_none_or(|level| level < BEAT && lowest.is_alone);
        let struck = self.over(bass).rfind(|lowest| lowest.struck_at.is_some())?;
        (!self.is_lowest(bass) && self.over(bass).all(is_touched)).then_some((struck.slice, struck.note))
    }

    /// Reports whether the lowest bass the chord has had is a note of the pitch class of `bass`.
    pub fn is_lowest(&self, bass: Tpc) -> bool {
        let lowest = self.0.iter().min_by_key(|lowest| lowest.note.midi);
        lowest.is_some_and(|lowest| pitch_class(lowest.note.tpc) == pitch_class(bass))
    }

    /// The strongest metric level at which `bass` was struck.
    fn level(&self, bass: Tpc) -> Option<Option<u8>> {
        self.over(bass).map(|lowest| lowest.struck_at).max()
    }

    fn over(&self, bass: Tpc) -> impl DoubleEndedIterator<Item = &Lowest> {
        self.0.iter().filter(move |lowest| pitch_class(lowest.note.tpc) == pitch_class(bass))
    }
}

fn is_member(chord: Chord, tpc: Tpc) -> bool {
    chord.member_index_enharmonic(tpc).is_some()
}

/// Returns the lowest note of slice `at`, where it is a member of the chord.
fn lowest(slice: &Slice, at: usize, chord: Chord) -> Option<Lowest> {
    let note = *slice.bass().filter(|note| is_member(chord, note.tpc))?;
    let mut struck = slice.notes.iter().filter(|other| other.attacked);
    let is_alone = struck.all(|other| pitch_class(other.tpc) == pitch_class(note.tpc))
        && !sounding::state(&slice.notes, chord);
    Some(Lowest { slice: at, note, struck_at: note.attacked.then_some(slice.metric_level), is_alone })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Quality;

    /// Returns slices an eighth note long from a downbeat of 4/4, each with the notes struck there, lowest first, as names
    /// and MIDI numbers.
    fn slices(specs: &[&[(&str, i32)]]) -> Vec<Slice> {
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
        (basses.is_still_heard(&slices, now, chord, bass), basses.figure_note(bass).is_some())
    }

    #[test]
    fn a_broken_chord_keeps_the_bass_that_led_it() {
        let arpeggio: [&[(&str, i32)]; 4] = [&[("C", 48)], &[("E", 52)], &[("G", 55)], &[("E", 52)]];
        assert_eq!(in_c_major(&arpeggio, "C"), (true, false));
        assert_eq!(in_c_major(&arpeggio, "E"), (false, true));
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
    }

    #[test]
    fn a_chord_goes_on_over_the_bass_that_led_it_under_whole_chords() {
        let over_c: &[(&str, i32)] = &[("C", 48), ("G", 67), ("E", 76)];
        let over_e: &[(&str, i32)] = &[("E", 40), ("G", 67), ("C", 72)];
        assert!(in_c_major(&[over_c, over_e], "C").0, "E is struck on a weaker part of the beat");
        assert!(!in_c_major(&[over_e, over_c, over_c], "C").0, "E led the chord");
        let next_bar = [over_c, over_c, over_c, over_c, over_c, over_c, over_c, over_c, over_e];
        assert!(!in_c_major(&next_bar, "C").0, "E, a lower bass, is struck on as strong a beat");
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
        let scale: [&[(&str, i32)]; 5] =
            [&[("C", 48)], &[("G", 67)], &[("A", 69)], &[("B", 71)], &[("E", 52)]];
        assert!(!in_c_major(&scale, "C").0, "a run that no member ends");
        let whole: [&[(&str, i32)]; 5] =
            [&[("C", 48), ("E", 64)], &[("G", 67)], &[("A", 69)], &[("B", 71)], &[("C", 72)]];
        assert!(in_c_major(&whole, "C").0);
    }

    /// Whether C major over E is still heard at the last slice under a line that goes on alone.
    fn is_under_line(specs: &[&[(&str, i32)]]) -> bool {
        let (slices, now) = (slices(specs), specs.len() - 1);
        let (chord, bass) =
            (Chord::new(tpc_from_name("C").unwrap(), Quality::Major), tpc_from_name("E").unwrap());
        Basses::of(&slices, now, chord, 0).is_heard_under_a_line(&slices, now, chord, bass)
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
