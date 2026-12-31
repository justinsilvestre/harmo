//! The notes round a moment over the stretches a chord there may last: the part of the beat, the beat, the half bar and the bar.
//! Nothing at the moment says how long its chord lasts, and "chord-spans" of each of these lengths occur (Temperley 2001,
//! pp. 150–151).

use super::{Standing, chord_window};
use crate::offers::beat::unit;
use crate::pitch::{Tpc, pitch_class, tpc_from_name};
use crate::rules::grounds::HeardNote;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;
use crate::theory::label::Label;

/// The metrical units over which a chord is judged, by level: the part of the beat, the beat, the half bar and the bar.
const LEVELS: [u8; 4] = [1, 2, 3, 4];

/// How many of the units reach no further than the one above the beat: the half bar where the bar has an even number of beats and
/// more than two, else the bar.
const NEAR: usize = 3;

/// The notes heard in each of the units round a moment, the shortest first.
#[derive(Clone, Default)]
pub struct Spans(Vec<Span>);

/// The notes heard in one unit.
#[derive(Clone)]
pub struct Span {
    pub name: &'static str,
    slices: Vec<Sounding>,
}

impl Span {
    /// Its first and last slice.
    pub fn within(&self) -> (usize, usize) {
        let at = |slice: Option<&Sounding>| slice.map_or(0, |slice| slice.at);
        (at(self.slices.first()), at(self.slices.last()))
    }
}

/// The pitch classes heard in a slice, as bit sets.
#[derive(Clone)]
struct Sounding {
    all: u16,
    /// Those struck in it, or all where the unit begins with it.
    entering: u16,
    /// Its place among the slices.
    at: usize,
    /// Whether it belongs to the notes on which the moment's readings are compared (`chord_window`).
    is_compared: bool,
}

impl Spans {
    pub fn of(slices: &[Slice], now: usize) -> Spans {
        let compared = chord_window(slices, now).0.window();
        let bar = unit(slices, now, 4).window();
        let span = |level: u8| {
            let window = unit(slices, now, level).window();
            let name = match level {
                1 => "part of the beat",
                2 => "beat",
                3 if window != bar => "half bar",
                _ => "bar",
            };
            let sounding = |at: usize| Sounding {
                all: pitch_classes(&slices[at], false),
                entering: pitch_classes(&slices[at], at > window.0),
                at,
                is_compared: (compared.0..compared.1).contains(&at),
            };
            Span { name, slices: (window.0..window.1).map(sounding).collect() }
        };
        Spans(LEVELS.into_iter().map(span).collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = &Span> {
        self.0.iter()
    }

    /// The part of the beat in which the moment falls.
    pub fn part(&self) -> &Span {
        &self.0[0]
    }

    /// How many notes the chord leaves unexplained, on average over the units up to the one above the beat: each is as likely as
    /// the others to be how long the chord lasts. A whole bar of four beats holds the notes of too many other chords.
    pub fn unexplained_on_average(&self, chord: &Judged) -> Unexplained {
        let near = &self.0[..self.0.len().min(NEAR)];
        let counts: Vec<(usize, usize)> = near.iter().map(|span| chord.outside_and_missing(span)).collect();
        let average = |total: usize| total as f64 / near.len().max(1) as f64;
        Unexplained {
            outside: average(counts.iter().map(|(outside, _)| outside).sum()),
            missing: average(counts.iter().map(|(_, missing)| missing).sum()),
        }
    }
}

/// What a chord leaves unexplained over some notes: how many of them lie outside it, each time one is struck, and how many of its
/// members do not sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unexplained {
    pub outside: f64,
    pub missing: f64,
}

impl Unexplained {
    pub fn total(&self) -> f64 {
        self.outside + self.missing
    }
}

fn pitch_classes(slice: &Slice, only_struck: bool) -> u16 {
    let notes = slice.notes.iter().filter(|note| !only_struck || note.attacked);
    notes.fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// A reading's chord as it is judged over a span.
pub struct Judged {
    /// The pitch classes of its members, as a bit set.
    chord: u16,
    /// The notes of the beat that stand for a member of it (`stand_ins`), and those members.
    stand_ins: u16,
    stood_for: u16,
}

impl Judged {
    /// The chord of a reading, given what `chord_tones` found in it.
    pub fn of(label: &Label, standing: &Standing) -> Judged {
        let set = |names: &mut dyn Iterator<Item = &String>| {
            names.filter_map(|name| tpc_from_name(name)).fold(0, |set, note| set | 1 << pitch_class(note))
        };
        Judged {
            chord: label.chord().members().fold(0, |set, note| set | 1 << pitch_class(note)),
            stand_ins: set(&mut standing.stands_for.iter().map(|stand_in| &stand_in.note)),
            stood_for: set(&mut standing
                .stands_for
                .iter()
                .chain(&standing.in_place_of_fifth)
                .map(|stand_in| &stand_in.member)),
        }
    }

    /// The chord of a reading without the members that `chord_tones` found not to count as its own: a root that only passes, or a
    /// seventh that decorates the triad or goes on another way than down by step. Such a note is explained no better around the
    /// moment than on the beat.
    pub fn as_heard(label: &Label, standing: &Standing) -> Judged {
        let whole = Judged::of(label, standing);
        let names = [&standing.apparent, &standing.decorating, &standing.unresolved].into_iter().flatten();
        let not_its_own =
            names.filter_map(|name| tpc_from_name(name)).fold(0, |set, note| set | 1u16 << pitch_class(note));
        Judged { chord: whole.chord & !not_its_own, ..whole }
    }

    /// How many notes the chord leaves unexplained over a span: each pitch class outside it sounding as the span begins or
    /// struck later, once for each slice where it is struck, and each of its members that never sounds. Among the notes on which
    /// the readings are compared, a note that stands for a member counts as that member.
    pub fn unexplained(&self, span: &Span) -> usize {
        let (outside, missing) = self.outside_and_missing(span);
        outside + missing
    }

    fn outside_and_missing(&self, span: &Span) -> (usize, usize) {
        let mut outside = 0;
        let missing = self.each_outside(span, |_, notes| outside += notes.count_ones());
        (outside as usize, missing.count_ones() as usize)
    }

    /// Returns the notes that `unexplained` counts, each where it is counted, and the members of `chord`, the reading's, that it
    /// counts as missing.
    pub fn left_unexplained(
        &self,
        span: &Span,
        chord: Chord,
        slices: &[Slice],
    ) -> (Vec<HeardNote>, Vec<Tpc>) {
        let mut outside = Vec::new();
        let missing = self.each_outside(span, |at, notes| {
            let is_entering = |note: &SliceNote| note.attacked || at == span.slices[0].at;
            let of_class = |class: u8| {
                HeardNote::find(slices, at, |note| pitch_class(note.tpc) == class && is_entering(note))
            };
            outside.extend((0..12).filter(|class| notes & 1 << class != 0).filter_map(of_class));
        });
        let is_missing = |member: &Tpc| missing & 1 << pitch_class(*member) != 0;
        (outside, chord.members().filter(is_missing).collect())
    }

    /// Gives `count` the notes outside the chord that sound as the span begins or are struck later, slice by slice, and returns
    /// the members that never sound.
    fn each_outside(&self, span: &Span, mut count: impl FnMut(usize, u16)) -> u16 {
        let mut heard = 0u16;
        for slice in &span.slices {
            let (stand_ins, stood_for) =
                if slice.is_compared { (self.stand_ins, self.stood_for) } else { (0, 0) };
            heard |= slice.all | stood_for;
            count(slice.at, slice.entering & !(self.chord | stand_ins));
        }
        self.chord & !heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::StandIn;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::theory::chord::Quality;

    fn judged(root: &str, quality: Quality) -> Judged {
        Judged::of(&reading(C, None, (root, quality)), &Standing::default())
    }

    /// Over G, the C and E of a six-four move on to B and D: they stand for these in V, which leaves nothing unexplained on the
    /// first beat.
    #[test]
    fn a_note_that_stands_for_a_member_counts_as_that_member() {
        let spans = Spans::of(&beats(&[&["G", "C", "E"], &["G", "B", "D"]]), 0);
        let stand_in =
            |note: &str, member: &str| StandIn { note: note.into(), member: member.into(), is_sixth: false };
        let standing =
            Standing { stands_for: vec![stand_in("C", "B"), stand_in("E", "D")], ..Standing::default() };
        let five = reading(C, None, ("G", Quality::Major));
        let count = |standing: &Standing| Judged::of(&five, standing).unexplained(spans.part());
        assert_eq!((count(&Standing::default()), count(&standing)), (4, 0));
    }

    /// Over F, A and E♭, D comes in where the C of V⁷ in B♭ would be: C isn't missing, and D still lies outside the chord.
    #[test]
    fn a_fifth_with_a_sixth_in_its_place_is_not_missing_around_the_moment() {
        let spans = Spans::of(&beats(&[&["F", "A", "Eb"], &["F", "A", "D"]]), 1);
        let five = reading(C, None, ("F", Quality::DominantSeventh));
        let in_place_of_fifth = Some(StandIn { note: "D".into(), member: "C".into(), is_sixth: false });
        let standing = Standing { in_place_of_fifth, ..Standing::default() };
        let count = |standing: &Standing| spans.unexplained_on_average(&Judged::of(&five, standing));
        let (without, with) = (count(&Standing::default()), count(&standing));
        assert!(without.missing > with.missing);
        assert_eq!(without.outside, with.outside);
    }

    /// D minor passes on the second beat of a bar in C major: it explains its own beat, and C major the half bar and the bar better.
    #[test]
    fn a_chord_that_passes_explains_less_over_longer_units() {
        let c: &[&str] = &["C", "E", "G"];
        let spans = Spans::of(&beats(&[c, &["D", "F", "A"], c, c]), 1);
        let counts = |chord: Judged| spans.iter().map(|span| chord.unexplained(span)).collect::<Vec<_>>();
        assert_eq!(counts(judged("D", Quality::Minor)), [0, 0, 3, 9]);
        assert_eq!(counts(judged("C", Quality::Major)), [6, 6, 3, 3]);
    }

    #[test]
    fn the_units_up_to_the_half_bar_count_alike_in_the_average() {
        let c: &[&str] = &["C", "E", "G"];
        let spans = Spans::of(&beats(&[c, &["D", "F", "A"], c, c]), 1);
        assert_eq!(spans.unexplained_on_average(&judged("D", Quality::Minor)).total(), 1.0);
    }

    /// C, E and G last the half bar with a B that only decorates I⁷ on the beat: it explains the B no better than I does.
    #[test]
    fn a_seventh_that_only_decorates_is_not_explained_around_the_moment() {
        let spans = Spans::of(&beats(&[&["C", "E", "G", "B"], &["C", "E", "G", "B"]]), 0);
        let seventh = reading(C, None, ("C", Quality::MajorSeventh));
        let decorating = Standing { decorating: vec!["B".into()], ..Standing::default() };
        let counted = |standing| spans.unexplained_on_average(&Judged::as_heard(&seventh, &standing));
        assert_eq!(counted(Standing::default()).total(), 0.0);
        assert_eq!(counted(decorating), spans.unexplained_on_average(&judged("C", Quality::Major)));
    }
}
