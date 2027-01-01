//! A chord that is heard again on the other side of the moment, so that what sounds between may only decorate it.
//!
//! "We prefer to give each segment the same root as previous or following segments" (Temperley 2001, p. 149), and each change
//! of root counts against an analysis, the more so on a weak beat (pp. 150, 156). Where a chord comes back after a short, weaker
//! stretch, one change of chord always brings another, away and back, which hearing the chord go on spares the listener. The
//! textbooks hear it so: a "prolonged harmony" is sustained "by means of one or more subordinate harmonies", passing and
//! neighbour chords (Caplin 2024, pp. 23–24), and most often frames them; a passing chord is "inserted between two more structurally
//! important chords" and "serves to connect or prolong them" (Kostka, Payne and Almén 2023, p. 662); such chords "extend and
//! intensify" the harmony on both sides (Aldwell, Schachter and Cadwallader 2019, p. 157).
//!
//! The dominant and the leading-tone chord of that chord lead back to it, so they have work of their own between its two
//! statements. A chord that sounds whole and has little in common with it is stated by the notes themselves.

use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};

/// A chord heard before the moment and again after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Returning {
    pub chord: Chord,
    /// The slice at which its statement before the moment begins, and the one just after it.
    pub before: (usize, usize),
    /// The slice at which it is heard again.
    pub back: usize,
}

impl Returning {
    /// Whether the chord is this one, with or without the seventh of a dominant.
    pub fn is_of(&self, chord: Chord) -> bool {
        is_plain(chord.quality) && triad(chord) == triad(self.chord)
    }

    pub fn members(&self) -> impl Iterator<Item = Tpc> {
        Chord::new(self.chord.root, triad(self.chord).1).members()
    }
}

/// The chord that returns around the slice `now`, where `chord_at` gives the chord first heard at each slice, if any. It is asked for
/// slices after `now` only where a chord before it could return there.
pub fn returning(
    slices: &[Slice],
    now: usize,
    chord_at: impl Fn(usize) -> Option<Chord>,
) -> Option<Returning> {
    let music = Music { slices, chord_at };
    let here = music.begun(now, now)?;
    let earlier = music.before(&here);
    let framing = |between: Vec<Stay>| {
        let before = music.before(between.first()?)?;
        music.may_return(&before, &between).then_some(Framed { before, between })
    };
    let one = framing(vec![here]);
    let two = earlier.and_then(|earlier| framing(vec![earlier, here]));
    let latest =
        [&one, &two].into_iter().flatten().map(|framed| music.latest_return(framed)).fold(0.0, f64::max);
    let end = music.end(&here, latest)?;
    let whole = Stay { to: end - 1, ..here };
    let after_one = |one: &Framed| {
        let later = Stay { first: end, to: end, chord: (music.chord_at)(end)? };
        let back = music.end(&later, music.latest_return(one))?;
        music.returns(&one.before, &[whole, Stay { to: back - 1, ..later }], back)
    };
    let after_two = |two: &Framed| music.returns(&two.before, &[*two.between.first()?, whole], end);
    one.as_ref()
        .and_then(|one| music.returns(&one.before, &[whole], end).or_else(|| after_one(one)))
        .or_else(|| after_two(two.as_ref()?))
}

/// A stretch over which one chord goes on, from the first slice up to `to`, with the chord at the first.
#[derive(Clone, Copy)]
struct Stay {
    first: usize,
    to: usize,
    chord: Chord,
}

/// A chord before the moment, and the chords heard since, of which there are at most two in all before it returns.
struct Framed {
    before: Stay,
    between: Vec<Stay>,
}

struct Music<'a, C> {
    slices: &'a [Slice],
    chord_at: C,
}

impl<C: Fn(usize) -> Option<Chord>> Music<'_, C> {
    /// The stay of the chord at the slice `at`, up to it, in the phrase of the slice `other`.
    fn begun(&self, at: usize, other: usize) -> Option<Stay> {
        let is_phrase = |at: usize| self.slices[at].phrase == self.slices[other].phrase;
        let chord = Some(at).filter(|&at| is_phrase(at)).and_then(&self.chord_at)?;
        let goes_on = |&at: &usize| {
            is_phrase(at) && (self.chord_at)(at).is_some_and(|other| triad(other) == triad(chord))
        };
        let first = (0..at).rev().take_while(goes_on).last().unwrap_or(at);
        Some(Stay { first, to: at, chord: (self.chord_at)(first)? })
    }

    /// The stay that ends where `stay` begins.
    fn before(&self, stay: &Stay) -> Option<Stay> {
        self.begun(stay.first.checked_sub(1)?, stay.first)
    }

    /// The slice after `stay` at which another chord comes in, if one does, in the same phrase and by the time `latest`.
    fn end(&self, stay: &Stay, latest: f64) -> Option<usize> {
        let is_near = |&at: &usize| {
            self.slices[at].phrase == self.slices[stay.to].phrase && self.slices[at].start <= latest + 1e-6
        };
        let chords = (stay.to + 1..self.slices.len()).take_while(is_near).map(|at| (at, (self.chord_at)(at)));
        let (at, chord) = chords
            .into_iter()
            .find(|(_, chord)| chord.is_none_or(|chord| triad(chord) != triad(stay.chord)))?;
        chord.map(|_| at)
    }

    /// The last time at which the chord may return, since what lies between lasts no longer than the chord did.
    fn latest_return(&self, framed: &Framed) -> f64 {
        let begins = |stay: &Stay| self.slices[stay.first].start;
        framed.between.first().map_or(0.0, |first| 2.0 * begins(first) - begins(&framed.before))
    }

    /// Whether the chords `between`, up to the moment, may only decorate the chord before them: each of them may, and they begin on
    /// a weaker beat than it does.
    fn may_return(&self, before: &Stay, between: &[Stay]) -> bool {
        let level = |stay: &Stay| self.slices[stay.first].metric_level;
        (self.chord_at)(before.to).is_some_and(|chord| is_plain(chord.quality))
            && between.first().is_some_and(|first| level(first) < level(before))
            && between.iter().all(|stay| self.may_decorate(stay, before.chord))
    }

    /// Whether the chord of the stay is another than `main`, and neither leads to it nor is stated by the notes themselves.
    fn may_decorate(&self, stay: &Stay, main: Chord) -> bool {
        triad(stay.chord) != triad(main) && !leads_to(stay.chord, main) && !self.is_stated(stay, main)
    }

    /// Whether the chord of the stay sounds whole at one of its slices so far, with more than one note that `main` lacks.
    fn is_stated(&self, stay: &Stay, main: Chord) -> bool {
        let own = classes(stay.chord.members());
        let sounds_whole = |slice: &Slice| own & !classes(slice.notes.iter().map(|note| note.tpc)) == 0;
        (own & !classes(main.members())).count_ones() > 1
            && self.slices[stay.first..=stay.to].iter().any(sounds_whole)
    }

    /// The chord before, if it is heard again at the slice `back`, no later than it may be, and all that lies between may only decorate
    /// it.
    fn returns(&self, before: &Stay, between: &[Stay], back: usize) -> Option<Returning> {
        let framed = Framed { before: *before, between: between.to_vec() };
        let is_same = triad((self.chord_at)(back)?) == triad(before.chord);
        let is_in_time = self.slices[back].start <= self.latest_return(&framed) + 1e-6;
        let chord = (self.chord_at)(before.to)?;
        let returns = is_same && is_in_time && self.may_return(before, between);
        returns.then_some(Returning { chord, before: (before.first, before.to + 1), back })
    }
}

pub(super) fn classes(notes: impl Iterator<Item = Tpc>) -> u16 {
    notes.fold(0, |set, note| set | 1 << pitch_class(note))
}

/// The pitch class of the chord's root, and its quality without a seventh.
pub(super) fn triad(chord: Chord) -> (u8, Quality) {
    (pitch_class(chord.root), chord.quality.triad().unwrap_or(chord.quality))
}

/// Whether the chord is a triad or a dominant seventh chord. The seventh of any other chord moves on, so it isn't a chord to stay on.
fn is_plain(quality: Quality) -> bool {
    !quality.is_seventh() || quality == Quality::DominantSeventh
}

/// Whether the chord is the dominant or the leading-tone chord of `goal`.
pub(super) fn leads_to(chord: Chord, goal: Chord) -> bool {
    match ((pitch_class(chord.root) + 12 - pitch_class(goal.root)) % 12, triad(chord).1) {
        (7, Quality::Major) => chord.quality != Quality::MajorSeventh,
        (11, Quality::Diminished) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::beats;
    use crate::pitch::tpc_from_name;

    /// The chord heard first on a beat and the notes that sound there.
    type Heard = (&'static str, &'static [&'static str]);

    const C: Chord = Chord { root: 0, quality: Quality::Major };

    fn chord(name: &str) -> Chord {
        let (root, quality) = match name.split_once(' ') {
            Some((root, "m")) => (root, Quality::Minor),
            Some((root, "7")) => (root, Quality::DominantSeventh),
            Some((root, "dim")) => (root, Quality::Diminished),
            Some((root, "M7")) => (root, Quality::MajorSeventh),
            _ => (name, Quality::Major),
        };
        Chord::new(tpc_from_name(root).expect("a note"), quality)
    }

    /// What returns around the beat `now` of 4/4, where these chords are heard first, one a beat, each with the notes given or its
    /// own.
    fn around(now: usize, heard: &[Heard]) -> Option<Returning> {
        let notes: Vec<&[&str]> = heard.iter().map(|(_, notes)| *notes).collect();
        returning(&beats(&notes), now, |at| Some(chord(heard[at].0)))
    }

    const CEG: Heard = ("C", &["C", "E", "G"]);

    /// Over C and E, G goes up to A and back: the sixth chord on C, A minor, only decorates C major.
    #[test]
    fn a_short_weak_chord_between_two_statements_of_another_may_decorate_it() {
        let found = around(1, &[CEG, ("A m", &["C", "E", "A"]), CEG]).expect("C returns");
        assert_eq!(found, Returning { chord: C, before: (0, 1), back: 2 });
        assert!(found.is_of(chord("C 7")) && !found.is_of(chord("C M7")) && !found.is_of(chord("A m")));
        let seventh = around(1, &[("G 7", &["G", "B", "D", "F"]), ("C", &["G", "C"]), ("G", &["G"])]);
        assert_eq!(seventh.map(|found| found.chord), Some(chord("G 7")));
    }

    /// Two chords between, together no longer than the first statement.
    #[test]
    fn two_chords_between_count_at_either_of_them() {
        let (d, a): (Heard, Heard) = (("D m", &["D", "F"]), ("A m", &["E", "A"]));
        let found = around(2, &[CEG, CEG, d, a, CEG]);
        assert_eq!(found, Some(Returning { chord: C, before: (0, 2), back: 4 }));
        assert_eq!(around(3, &[CEG, CEG, d, a, CEG]), found);
        assert!(around(1, &[CEG, d, a, CEG]).is_none(), "they last longer");
        assert!(around(4, &[CEG, CEG, CEG, d, a, ("F", &["F"]), CEG]).is_none(), "three between");
    }

    #[test]
    fn a_chord_with_work_of_its_own_does_not_decorate() {
        assert!(around(1, &[CEG, ("G", &["G", "B"]), CEG]).is_none(), "the dominant");
        assert!(around(1, &[CEG, ("B dim", &["B", "D"]), CEG]).is_none(), "the leading-tone chord");
        assert!(
            around(1, &[CEG, ("D m", &["D", "F", "A"]), CEG]).is_none(),
            "a whole chord with other notes"
        );
        assert!(around(1, &[CEG, ("D m", &["D", "F"]), CEG]).is_some());
    }

    #[test]
    fn the_chord_returns_after_a_weaker_moment_in_the_same_phrase() {
        let f: Heard = ("F", &["F", "A"]);
        assert!(around(2, &[CEG, CEG, f, CEG]).is_some());
        assert!(around(2, &[f, CEG, ("D m", &["D", "F"]), CEG]).is_none(), "on a stronger beat");
        assert!(around(1, &[CEG, f]).is_none(), "nothing heard after it");
        assert!(around(0, &[CEG, f, CEG]).is_none(), "nothing heard before it");
        assert!(
            around(1, &[("F M7", &["F", "E"]), ("D m", &["D", "F"]), f]).is_none(),
            "its seventh moves on"
        );
    }
}
