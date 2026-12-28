//! Going back from a cadence: where the music comes to a cadence in a key, the listener can hear in that key the chords that led to
//! it too: "the continuation makes us reinterpret in retrospect" (Aldwell, Schachter and Cadwallader 2019, p. 248).
//!
//! How far back the key may reach is for the key finding to say (`KeyFits`): as far as its likeliest account of the music that has
//! the key at the cadence stays in it. That is how the model captures "'revision': changing one's initial interpretation of a
//! segment based on subsequent events" (Temperley 2007, p. 89). There the key begins at "the first chord that
//! seems to be functioning more naturally in the second key than in the first one" (Kostka, Payne and Almén 2023, p. 304).
//!
//! This only decides which reading is listed first. Whether the music moves to the key or only tonicizes it stays open, and
//! readings in both keys go on being offered.
//!
//! Everything is judged from the readings as they are ranked before the listener goes back from any cadence.

use super::chords;
use super::least_cost::WholeCost;
use super::{
    KEYS, KeyFits, Moment, SegmentsHeard, Standing, compare, groups, key_index, key_name, standings,
};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class, tpc_name};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use serde::Serialize;
use std::sync::{Arc, OnceLock};

/// Amounts closer than this are the same.
const EVEN: f64 = 1e-6;

/// A stretch of music heard in the key of the cadence it leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct LookBack {
    /// The key of the cadence, by its index.
    pub key: usize,
    /// The slice at which the key begins.
    pub from: usize,
    /// The slice at which the tonic of the cadence arrives, the last of the stretch.
    pub arrival: usize,
    pub begins: Begins,
}

/// Why the key of a cadence begins where it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins {
    /// With the first chord that belongs to it and not to the key the account has before, given by its index.
    Chord { chord: Chord, before: usize },
    /// With the phrase, or with the piece: the account has no other key there.
    Phrase,
    /// With the tonic of the cadence: no chord before it belongs to this key alone.
    Cadence,
}

/// The cadence that makes a key clear, and where the key begins because of it, as a finding tells them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CadenceAhead {
    /// The slice at which the tonic of the cadence arrives.
    pub arrival: usize,
    /// The slice at which the key begins.
    pub from: usize,
    /// `chord`, `phrase` or `cadence`, as `Begins` tells them.
    pub begins: &'static str,
    /// The notes, from the root, of the chord with which it begins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chord: Vec<String>,
    /// The key before, to which that chord doesn't belong.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

impl LookBack {
    /// What a finding tells of the stretch, the key before spelled as close as can be to `near`.
    pub(super) fn told(&self, near: Tpc) -> CadenceAhead {
        let (begins, chord, before) = match self.begins {
            Begins::Chord { chord, before } => ("chord", Some(chord), Some(key_name(before, near))),
            Begins::Phrase => ("phrase", None, None),
            Begins::Cadence => ("cadence", None, None),
        };
        let chord = chord.iter().flat_map(|chord| chord.members()).map(tpc_name).collect();
        CadenceAhead { arrival: self.arrival, from: self.from, begins, chord, before }
    }
}

/// The readings offered at a slice, as they are ranked before the listener goes back from any cadence.
pub struct Ranked(Vec<RankedReading>);

struct RankedReading {
    label: Label,
    cost: WholeCost,
    /// Whether it shares the first rank.
    is_first: bool,
}

impl Ranked {
    pub fn of(moment: &Moment, labels: &[Label]) -> Ranked {
        let standings = standings(moment, labels);
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by(|&a, &b| compare(&standings[a], &standings[b]));
        let sorted: Vec<Vec<Standing>> = order.iter().map(|&at| standings[at].clone()).collect();
        let reading = |(&at, rank): (&usize, usize)| RankedReading {
            label: labels[at],
            cost: standings[at][0].cost.expect("the cost of a reading"),
            is_first: rank == 0,
        };
        Ranked(order.iter().zip(groups(&sorted)).map(reading).collect())
    }

    fn first(&self) -> impl Iterator<Item = &RankedReading> {
        self.0.iter().filter(|reading| reading.is_first)
    }

    /// Whether the tonic triad of the key, in root position, has as little against it as the reading ranked first.
    fn has_tonic_of(&self, key: usize) -> bool {
        let least = self.first().map(|reading| reading.cost.place().0).fold(f64::INFINITY, f64::min);
        self.0.iter().any(|reading| {
            key_of(&reading.label) == key
                && reading.cost.place().0 <= least + EVEN
                && is_over(&reading.label, 0)
                && matches!(reading.label.quality, Quality::Major | Quality::Minor)
        })
    }

    /// Whether V or V⁷ of the key, in root position, is offered, its chord as well heard as that of the reading ranked first. In
    /// which key that chord is heard first doesn't matter.
    fn has_dominant_of(&self, key: usize) -> bool {
        let heard_first = self.first().map(|reading| reading.cost.chord).fold(f64::NEG_INFINITY, f64::max);
        self.0.iter().any(|reading| {
            key_of(&reading.label) == key
                && reading.cost.chord <= heard_first + EVEN
                && is_over(&reading.label, 7)
                && matches!(reading.label.quality, Quality::Major | Quality::DominantSeventh)
        })
    }

    /// The chord ranked first that belongs to `key` and not to `before`, if any.
    fn turning(&self, key: usize, before: usize) -> Option<Chord> {
        let is_turning = |chord: &Chord| chords::belongs(*chord, key) && !chords::belongs(*chord, before);
        self.first().map(|reading| reading.label.chord()).find(is_turning)
    }
}

fn key_of(label: &Label) -> usize {
    key_index(pitch_class(label.key.tonic), label.key.mode)
}

/// Whether the reading's chord, not applied to another, is in root position over the note `steps` semitones above the tonic.
fn is_over(label: &Label, steps: u8) -> bool {
    label.tonicized.is_none()
        && label.inversion == 0
        && pitch_class(label.root) == (pitch_class(label.key.tonic) + steps) % 12
}

/// The stretches that lead to the cadences in the music heard, and the ranks from which they are found, each found once it is
/// asked for.
pub struct LookBacks {
    segments: Arc<SegmentsHeard>,
    /// The note held as the bass at each slice, if any, whether it sounds there or is remembered (`memory::bass`).
    basses: Vec<Option<Tpc>>,
    /// The readings at each slice, if any are offered there.
    ranked: Vec<OnceLock<Option<Ranked>>>,
    /// By the slice at which a cadence would arrive.
    by_arrival: Vec<OnceLock<Vec<Possible>>>,
}

/// A cadence that would let its key reach back as far as the slice `reach`, if it is heard.
struct Possible {
    key: usize,
    arrival: usize,
    reach: usize,
    /// The key that the account has before `reach`; none where `reach` begins the phrase.
    before: Option<usize>,
    heard: OnceLock<Option<LookBack>>,
}

impl LookBacks {
    pub fn new(segments: Arc<SegmentsHeard>, basses: Vec<Option<Tpc>>) -> LookBacks {
        LookBacks {
            segments,
            ranked: basses.iter().map(|_| OnceLock::new()).collect(),
            by_arrival: basses.iter().map(|_| OnceLock::new()).collect(),
            basses,
        }
    }

    /// The stretches in which the slice `now` lies, in the order of their cadences, where `rank` ranks the readings at a slice, if
    /// any are offered there. None are given where they would change nothing: where `keys`, the finding at that slice before
    /// going back, puts first the key of each.
    pub fn leading(
        &self,
        (slices, now): (&[Slice], usize),
        keys: &KeyFits,
        rank: &impl Fn(usize) -> Option<Ranked>,
    ) -> Vec<LookBack> {
        let ranked = |at: usize| self.ranked[at].get_or_init(|| rank(at)).as_ref();
        let arrivals = (now..slices.len()).take_while(|&at| slices[at].phrase == slices[now].phrase);
        let possible = arrivals.flat_map(|at| self.possible(slices, at));
        let (first, later): (Vec<&Possible>, Vec<&Possible>) = possible
            .filter(|one| one.reach <= now || one.arrival == now)
            .partition(|one| keys.is_first_by_fit(one.key));
        let heard = |possible: Vec<&Possible>| -> Vec<LookBack> {
            let heard = possible.into_iter().filter_map(|one| one.look_back(&ranked));
            heard.filter(|stretch| (stretch.from..=stretch.arrival).contains(&now)).collect()
        };
        let mut leading = heard(later);
        if !leading.is_empty() {
            leading.extend(heard(first));
            leading.sort_by_key(|stretch| (stretch.arrival, stretch.key));
        }
        leading
    }

    /// The cadences that could arrive at the slice `at`: at the start of a unit above the beat, in the phrase of the slice before,
    /// where the tonic is heard, sounding or as the bass held, and just before it the root of its dominant.
    fn possible(&self, slices: &[Slice], at: usize) -> &[Possible] {
        self.by_arrival[at].get_or_init(|| {
            if at == 0 || slices[at].metric_level <= BEAT_LEVEL || slices[at - 1].phrase != slices[at].phrase
            {
                return vec![];
            }
            let is_phrase = |other: &usize| slices[*other].phrase == slices[at].phrase;
            let phrase = (0..at).rev().take_while(is_phrase).last().unwrap_or(at);
            let possible = |key: usize| {
                let entered = self.segments.entered(at, key).filter(|(entered, _)| *entered > phrase);
                let (reach, before) = entered.map_or((phrase, None), |(reach, before)| (reach, Some(before)));
                Possible { key, arrival: at, reach, before, heard: OnceLock::new() }
            };
            let sounds = |slice: usize, class: usize| {
                let sounding = slices[slice].notes.iter().map(|note| note.tpc);
                sounding.chain(self.basses[slice]).any(|tpc| usize::from(pitch_class(tpc)) == class)
            };
            let could_close = |key: &usize| sounds(at, key / 2) && sounds(at - 1, (key / 2 + 7) % 12);
            (0..KEYS).filter(could_close).map(possible).collect()
        })
    }
}

impl Possible {
    /// The stretch that leads to the cadence, if it is heard: if a dominant goes to its tonic there, both in root position.
    fn look_back<'a>(&self, ranked: &impl Fn(usize) -> Option<&'a Ranked>) -> Option<LookBack> {
        let find = || {
            let is_heard = ranked(self.arrival)?.has_tonic_of(self.key)
                && ranked(self.arrival - 1)?.has_dominant_of(self.key);
            is_heard.then(|| self.found(ranked))
        };
        self.heard.get_or_init(find).clone()
    }

    fn found<'a>(&self, ranked: &impl Fn(usize) -> Option<&'a Ranked>) -> LookBack {
        let Possible { key, arrival, reach, before, .. } = *self;
        let turning =
            |before: usize| (reach..arrival).find_map(|at| Some((at, ranked(at)?.turning(key, before)?)));
        let (from, begins) = match before {
            None => (reach, Begins::Phrase),
            Some(before) => match turning(before) {
                Some((at, chord)) => (at, Begins::Chord { chord, before }),
                None => (arrival, Begins::Cadence),
            },
        };
        LookBack { key, from, arrival, begins }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::theory::key::Mode;

    const G: (&str, Mode) = ("G", Mode::Major);
    const G_MAJOR: usize = 14;
    const C_MAJOR: usize = 0;

    /// A reading with as much against its chord and against its key as given.
    fn weighed(label: Label, chord: f64, key: f64) -> RankedReading {
        let cost = WholeCost { chord, key, total: chord + key, behind: None, decided_by: None };
        RankedReading { label, cost, is_first: chord + key == 0.0 }
    }

    fn triad(root: &str, key: (&str, Mode)) -> Label {
        reading(key, None, (root, Quality::Major))
    }

    /// Two bars in C, then I in C, V of G for three beats, and G for a bar.
    fn turning_to_g() -> Vec<Slice> {
        let (c, f, g): (&[&str], &[&str], &[&str]) = (&["C", "E", "G"], &["F", "A", "C"], &["G", "B", "D"]);
        let d: &[&str] = &["D", "F#", "A"];
        beats(&[c, g, c, g, c, f, g, c, c, d, d, d, g, g, d, g])
    }

    /// The readings of that music, each heard first in C, though its last chord is as well heard as I in G.
    fn readings(at: usize) -> Ranked {
        let five_of_five = reading(C, Some(G), ("D", Quality::Major));
        Ranked(match at {
            9..=11 | 14 => vec![weighed(five_of_five, 0.0, 0.0), weighed(triad("D", G), 0.0, 5.0)],
            1 | 3 | 6 => vec![weighed(triad("G", C), 0.0, 0.0)],
            12.. => vec![weighed(triad("G", C), 0.0, 0.0), weighed(triad("G", G), 0.0, 0.0)],
            5 => vec![weighed(triad("F", C), 0.0, 0.0)],
            _ => vec![weighed(triad("C", C), 0.0, 0.0)],
        })
    }

    /// The stretches in which the slice `now` lies, where `change` alters the readings.
    fn stretches(slices: &[Slice], now: usize, change: impl Fn(&mut Ranked)) -> Vec<LookBack> {
        let ranked = |at: usize| {
            let mut readings = readings(at);
            change(&mut readings);
            Some(readings)
        };
        let keys =
            KeyFits { fits: std::array::from_fn(|key| -(key as f64)), ..KeyFits::of_slices(slices, 0, 0) };
        LookBacks::new(Arc::new(SegmentsHeard::of(slices)), vec![None; slices.len()]).leading(
            (slices, now),
            &keys,
            &ranked,
        )
    }

    #[test]
    fn a_key_begins_at_the_first_chord_that_belongs_to_it_alone() {
        let chord = Chord::new(triad("D", G).root, Quality::Major);
        let begins = Begins::Chord { chord, before: C_MAJOR };
        let expected = LookBack { key: G_MAJOR, from: 9, arrival: 12, begins };
        assert_eq!(stretches(&turning_to_g(), 10, |_| ()), [expected]);
    }

    #[test]
    fn a_key_goes_back_no_further_than_its_phrase() {
        let mut slices = turning_to_g();
        slices[11..].iter_mut().for_each(|slice| slice.phrase = 1);
        let found = stretches(&slices, 11, |_| ());
        assert_eq!((found[0].from, found[0].begins), (11, Begins::Phrase));
    }

    #[test]
    fn a_dominant_in_another_phrase_makes_no_cadence() {
        let mut slices = turning_to_g();
        slices[12..].iter_mut().for_each(|slice| slice.phrase = 1);
        assert_eq!(stretches(&slices, 11, |_| ()), []);
    }

    #[test]
    fn a_tonic_on_a_weak_beat_makes_no_cadence() {
        assert_eq!(stretches(&turning_to_g(), 15, |_| ()), []);
    }

    #[test]
    fn a_dominant_heard_less_well_than_the_chord_ranked_first_makes_no_cadence() {
        let worse = |readings: &mut Ranked| {
            let dominants = readings.0.iter_mut().filter(|one| one.label == triad("D", G));
            dominants.for_each(|one| one.cost.chord += 1.0);
        };
        assert_eq!(stretches(&turning_to_g(), 11, worse), []);
    }

    #[test]
    fn a_key_without_a_chord_of_its_own_begins_with_the_cadence() {
        let common = |readings: &mut Ranked| {
            let is_foreign = |one: &RankedReading| one.label == reading(C, Some(G), ("D", Quality::Major));
            readings.0.iter_mut().filter(|one| is_foreign(one)).for_each(|one| one.label = triad("C", C));
        };
        let found = stretches(&turning_to_g(), 12, common);
        assert_eq!((found[0].from, found[0].begins), (12, Begins::Cadence));
    }
}
