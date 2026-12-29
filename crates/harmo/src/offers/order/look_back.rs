//! Going back from an arrival: where the music makes a key clear, the listener can hear in that key the chords that led there
//! too: "the continuation makes us reinterpret in retrospect" (Aldwell, Schachter and Cadwallader 2019, p. 248).
//!
//! A key is made clear in two ways (`Arrival`). A cadence confirms it. Listeners don't wait for one, though: the chord
//! to reinterpret is likely "the chord just before the first dominant in the new key" (p. 249), and at a modulation to C, "the
//! arrival of the V" is where the chord before "pivots as IV/C" (Lerdahl 2001, p. 203). So the music may also come to rest on the dominant.
//! That counts only where the notes tell the key from the one heard before it (`tell`), "the consistent use of accidentals that
//! distinguish the second key from the first key" (Kostka, Payne and Almén 2023, p. 299), since the ear has "a tendency to
//! interpret foreign harmonies in terms of a key already established" (Piston and DeVoto 1987, p. 305).
//!
//! How far back the key may reach is for the key finding to say (`KeyFits`): as far as its likeliest account of the music that has
//! the key at the cadence stays in it. That is how the model captures "'revision': changing one's initial interpretation of a
//! segment based on subsequent events" (Temperley 2007, p. 89). There the key begins at "the first chord that
//! seems to be functioning more naturally in the second key than in the first one" (Kostka, Payne and Almén 2023, p. 304).
//! Without a cadence it begins with the chord before that one, if the key has that chord too: "Back up one chord" (p. 304).
//!
//! This only decides which reading is listed first. Whether the music moves to the key or only tonicizes it stays open, and
//! readings in both keys go on being offered.
//!
//! Everything is judged from the readings as they are ranked before the listener goes back from any arrival.

use super::chords;
use super::closes::scale;
use super::least_cost::WholeCost;
use super::resolution::essential;
use super::{
    KEYS, KeyFits, Moment, SegmentsHeard, Standing, compare, groups, key_index, key_name, standings,
};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class, tpc_name};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Mode;
use crate::theory::label::Label;
use serde::Serialize;
use std::sync::{Arc, OnceLock};

/// Amounts closer than this are the same.
const EVEN: f64 = 1e-6;

/// A stretch of music heard in the key of the arrival it leads to.
#[derive(Clone, Debug, PartialEq)]
pub struct LookBack {
    /// The key made clear, by its index.
    pub key: usize,
    /// The slice at which the key begins.
    pub from: usize,
    /// The slice at which the chord that makes the key clear arrives.
    pub arrival: usize,
    /// The last slice of the stretch.
    pub last: usize,
    pub by: Arrival,
    pub begins: Begins,
}

/// What makes a key clear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arrival {
    /// The tonic after its dominant, both in root position, at the start of a unit above the beat.
    Cadence,
    /// The dominant, on which the music comes to rest.
    HalfCadence,
}

/// Why the key begins where it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins {
    /// With the first chord that belongs to it and not to the key before, given by its index, or with the chord before that one;
    /// `at` is where the first one is heard.
    Chord { chord: Chord, at: usize, before: usize },
    /// With the phrase, or with the piece: the account has no other key there.
    Phrase,
    /// With the tonic of the cadence: no chord before it belongs to this key alone.
    Cadence,
}

/// The arrival that makes a key clear, and where the key begins because of it, as a finding tells them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ArrivalAhead {
    /// `cadence` or `half_cadence`, as `Arrival` tells them.
    pub by: &'static str,
    /// The slice at which the chord that makes the key clear arrives.
    pub arrival: usize,
    /// The slice at which the key begins.
    pub from: usize,
    /// `chord`, `phrase` or `cadence`, as `Begins` tells them.
    pub begins: &'static str,
    /// The notes, from the root, of the first chord that belongs to it and not to the key before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chord: Vec<String>,
    /// The slice at which that chord is heard, where the key begins with the chord before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turns_at: Option<usize>,
    /// The key before, to which that chord doesn't belong.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

impl LookBack {
    /// What a finding tells of the stretch, the key before spelled as close as can be to `near`.
    pub(super) fn told(&self, near: Tpc) -> ArrivalAhead {
        let by = match self.by {
            Arrival::Cadence => "cadence",
            Arrival::HalfCadence => "half_cadence",
        };
        let (begins, chord, before) = match self.begins {
            Begins::Chord { chord, at, before } => ("chord", Some((chord, at)), Some(key_name(before, near))),
            Begins::Phrase => ("phrase", None, None),
            Begins::Cadence => ("cadence", None, None),
        };
        let turns_at = chord.map(|(_, at)| at).filter(|&at| at != self.from);
        let chord = chord.iter().flat_map(|(chord, _)| chord.members()).map(tpc_name).collect();
        ArrivalAhead { by, arrival: self.arrival, from: self.from, begins, chord, turns_at, before }
    }
}

/// The readings offered at a slice, as they are ranked before the listener goes back from any arrival.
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

    /// Whether a reading in the key, its chord not applied to another and of the kind asked for, is offered with its chord as well
    /// heard as that of the reading ranked first. In which key that chord is heard first doesn't matter.
    fn hears(&self, key: usize, is_meant: impl Fn(&Label) -> bool) -> bool {
        let heard_first = self.first().map(|reading| reading.cost.chord).fold(f64::NEG_INFINITY, f64::max);
        self.0.iter().any(|reading| {
            key_of(&reading.label) == key
                && reading.cost.chord <= heard_first + EVEN
                && reading.label.tonicized.is_none()
                && is_meant(&reading.label)
        })
    }

    fn has_dominant_triad_of(&self, key: usize) -> bool {
        self.hears(key, |label| is_over(label, 7) && label.quality == Quality::Major)
    }

    /// Whether the dominant or the leading-tone chord of the key is heard, in any position.
    fn pulls_to(&self, key: usize) -> bool {
        self.hears(key, |label| match label.quality {
            Quality::Major | Quality::DominantSeventh => degree(label) == 7,
            Quality::Diminished | Quality::HalfDiminishedSeventh | Quality::DiminishedSeventh => {
                degree(label) == 11
            }
            _ => false,
        })
    }

    /// The key of the reading ranked first, unless a reading in `key` shares its rank.
    fn other_than(&self, key: usize) -> Option<usize> {
        let mut keys = self.first().map(|reading| key_of(&reading.label));
        let first = keys.next()?;
        (first != key && keys.all(|other| other != key)).then_some(first)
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

/// How many semitones the root of the reading's chord lies above the tonic.
fn degree(label: &Label) -> u8 {
    (pitch_class(label.root) + 12 - pitch_class(label.key.tonic)) % 12
}

/// Whether the reading's chord, not applied to another, is in root position over the note `steps` semitones above the tonic.
fn is_over(label: &Label, steps: u8) -> bool {
    label.tonicized.is_none()
        && label.inversion == 0
        && pitch_class(label.root) == (pitch_class(label.key.tonic) + steps) % 12
}

/// The stretches that lead to the arrivals in the music heard, and the ranks from which they are found, each found once it is
/// asked for.
pub struct LookBacks {
    segments: Arc<SegmentsHeard>,
    /// The note held as the bass at each slice, if any, whether it sounds there or is remembered (`memory::bass`).
    basses: Vec<Option<Tpc>>,
    /// Whether a new group is heard to begin at each slice (`group_boundary::begins_group`).
    begins_group: Vec<bool>,
    /// The pitch classes that sound at each slice other than as passing or neighbour notes, as a bit set.
    essential: Vec<OnceLock<u16>>,
    /// The readings at each slice, if any are offered there.
    ranked: Vec<OnceLock<Option<Ranked>>>,
    /// By the slice at which the chord would arrive that makes a key clear, or for a half cadence, the last of its dominant.
    by_arrival: Vec<OnceLock<Vec<Possible>>>,
}

/// An arrival that would let its key reach back as far as the slice `reach`, if it is heard.
struct Possible {
    key: usize,
    by: Arrival,
    /// The slice of the tonic, or for a half cadence, the last at which its dominant sounds.
    at: usize,
    reach: usize,
    /// The first slice of its phrase.
    phrase: usize,
    /// The last slice that could be heard in the key because of it.
    last: usize,
    /// The key that the account has before `reach`; none where `reach` begins the phrase.
    before: Option<usize>,
    heard: OnceLock<Option<LookBack>>,
}

/// The music heard, with the readings at each slice.
struct Listening<'a, R> {
    slices: &'a [Slice],
    found: &'a LookBacks,
    rank: &'a R,
}

impl LookBacks {
    pub fn new(segments: Arc<SegmentsHeard>, basses: Vec<Option<Tpc>>, begins_group: Vec<bool>) -> LookBacks {
        LookBacks {
            segments,
            essential: basses.iter().map(|_| OnceLock::new()).collect(),
            ranked: basses.iter().map(|_| OnceLock::new()).collect(),
            by_arrival: basses.iter().map(|_| OnceLock::new()).collect(),
            basses,
            begins_group,
        }
    }

    /// The stretches in which the slice `now` lies, in the order of their arrivals, where `rank` ranks the readings at a slice, if
    /// any are offered there. None are given where they would change nothing: where `keys`, the finding at that slice before
    /// going back, puts first the key of each.
    pub fn leading(
        &self,
        (slices, now): (&[Slice], usize),
        keys: &KeyFits,
        rank: &impl Fn(usize) -> Option<Ranked>,
    ) -> Vec<LookBack> {
        let music = Listening { slices, found: self, rank };
        let is_phrase = |&at: &usize| slices[at].phrase == slices[now].phrase;
        // An arrival before the moment matters while a key has all the notes heard since.
        let mut since = 0;
        let matters = |&at: &usize| {
            since |= self.essential(slices, at + 1);
            (0..KEYS).any(|key| since & !(scale(key) | triad(key)) == 0)
        };
        let earlier: Vec<usize> = (0..now).rev().take_while(is_phrase).take_while(matters).collect();
        let arrivals = earlier.into_iter().rev().chain((now..slices.len()).take_while(is_phrase));
        let possible = arrivals.flat_map(|at| self.possible(slices, at));
        let (first, later): (Vec<&Possible>, Vec<&Possible>) = possible
            .filter(|one| (one.earliest() <= now || one.at == now) && now <= one.last)
            .partition(|one| keys.is_first_by_fit(one.key));
        let heard = |possible: Vec<&Possible>| -> Vec<LookBack> {
            let heard = possible.into_iter().filter_map(|one| music.look_back(one));
            heard.filter(|stretch| (stretch.from..=stretch.last).contains(&now)).collect()
        };
        let mut leading = heard(later);
        if !leading.is_empty() {
            leading.extend(heard(first));
            leading.sort_by_key(|stretch| (stretch.arrival, stretch.key));
        }
        leading
    }

    /// The arrivals that could be heard at the slice `at`.
    fn possible(&self, slices: &[Slice], at: usize) -> &[Possible] {
        self.by_arrival[at].get_or_init(|| {
            let is_phrase = |other: &usize| slices[*other].phrase == slices[at].phrase;
            let phrase = (0..at).rev().take_while(is_phrase).last().unwrap_or(at);
            let possible = |(key, by, last): (usize, Arrival, usize)| {
                let entered = self.segments.entered(at, key).filter(|(entered, _)| *entered > phrase);
                let (reach, before) = entered.map_or((phrase, None), |(reach, before)| (reach, Some(before)));
                Possible { key, by, at, reach, phrase, last, before, heard: OnceLock::new() }
            };
            let cadences = self.cadences(slices, at).map(|key| (key, Arrival::Cadence, at));
            let half = self.half_cadences(slices, at).map(|(key, last)| (key, Arrival::HalfCadence, last));
            cadences.chain(half).map(possible).collect()
        })
    }

    /// The keys whose cadence could arrive at the slice: at the start of a unit above the beat, in the phrase of the slice before,
    /// where the tonic is heard, sounding or as the bass held, and just before it the root of its dominant.
    fn cadences(&self, slices: &[Slice], at: usize) -> impl Iterator<Item = usize> {
        let is_placed = goes_on(slices, at) && slices[at].metric_level > BEAT_LEVEL;
        let (before, here) =
            if is_placed { (self.heard(slices, at - 1), self.heard(slices, at)) } else { (0, 0) };
        (0..KEYS).filter(move |key| holds(here, key / 2) && holds(before, key / 2 + 7))
    }

    /// The keys on whose dominant the music could rest at the slice, the last at which a note sounds before a new group begins, by
    /// the note in the bass; with the last slice of the group.
    fn half_cadences(&self, slices: &[Slice], at: usize) -> impl Iterator<Item = (usize, usize)> {
        let next = (at + 1..slices.len()).find(|&next| !slices[next].notes.is_empty());
        let rests = !slices[at].notes.is_empty() && next.is_some_and(|next| self.begins_group[next]);
        let bass = self.basses[at].filter(|_| rests).map(|bass| usize::from(pitch_class(bass)));
        let keys = bass
            .into_iter()
            .flat_map(|bass| [Mode::Major, Mode::Minor].map(|mode| key_index(((bass + 5) % 12) as u8, mode)));
        keys.map(move |key| (key, next.map_or(at, |next| next - 1)))
    }

    /// The pitch classes heard at the slice, sounding or as the bass held, as a bit set.
    fn heard(&self, slices: &[Slice], at: usize) -> u16 {
        let sounding = slices[at].notes.iter().map(|note| note.tpc);
        sounding.chain(self.basses[at]).fold(0, |set, note| set | 1 << pitch_class(note))
    }

    fn essential(&self, slices: &[Slice], at: usize) -> u16 {
        *self.essential[at].get_or_init(|| essential(slices, at))
    }
}

/// Whether the slice goes on with the phrase of the one before.
fn goes_on(slices: &[Slice], at: usize) -> bool {
    at > 0 && slices[at - 1].phrase == slices[at].phrase
}

fn holds(notes: u16, class: usize) -> bool {
    notes & 1 << (class % 12) != 0
}

/// The pitch classes of the key's tonic triad, as a bit set.
fn triad(key: usize) -> u16 {
    let third = if key.is_multiple_of(2) { 4 } else { 3 };
    [0, third, 7].iter().fold(0, |set, step| set | 1 << ((key / 2 + step) % 12))
}

/// The first of the slices, given with their notes, that holds a note of only one of the two keys, and whether it speaks for `key`:
/// whether it holds none of only the other.
fn tell(mut slices: impl Iterator<Item = (usize, u16)>, key: usize, other: usize) -> Option<(usize, bool)> {
    slices.find_map(|(at, notes)| {
        let only = |a: usize, b: usize| notes & scale(a) & !scale(b) != 0;
        (only(key, other) || only(other, key)).then(|| (at, !only(other, key)))
    })
}

impl Possible {
    /// The first slice that could be heard in the key because of it.
    fn earliest(&self) -> usize {
        if self.by == Arrival::Cadence { self.reach } else { self.phrase }
    }

    fn stretch(&self, from: usize, arrival: usize, last: usize, begins: Begins) -> LookBack {
        LookBack { key: self.key, from, arrival, last, by: self.by, begins }
    }
}

impl<'a, R: Fn(usize) -> Option<Ranked>> Listening<'a, R> {
    fn ranked(&self, at: usize) -> Option<&'a Ranked> {
        self.found.ranked[at].get_or_init(|| (self.rank)(at)).as_ref()
    }

    /// The stretch that leads to the arrival, if it is heard.
    fn look_back(&self, one: &Possible) -> Option<LookBack> {
        let find = || match one.by {
            Arrival::Cadence => self.to_cadence(one),
            Arrival::HalfCadence => self.to_half_cadence(one),
        };
        one.heard.get_or_init(find).clone()
    }

    /// The stretch that leads to a cadence: a dominant that goes to its tonic, both in root position.
    fn to_cadence(&self, one: &Possible) -> Option<LookBack> {
        let Possible { key, at, reach, before, .. } = *one;
        if !self.ranked(at)?.has_tonic_of(key) || !self.ranked(at - 1)?.has_dominant_of(key) {
            return None;
        }
        let (from, begins) = match before {
            None => (reach, Begins::Phrase),
            Some(before) => match self.turning(reach..at, key, before) {
                Some((at, chord)) => (at, Begins::Chord { chord, at, before }),
                None => (at, Begins::Cadence),
            },
        };
        Some(one.stretch(from, at, at, begins))
    }

    /// The stretch that leads to a half cadence: the music comes to rest on the key's dominant "as a consonant triad in root
    /// position" (Caplin 2024, p. 191), and of the notes heard up to there, the last to tell the key from the one before belongs to
    /// it. None where that dominant is the tonic of the key before, reached from its own dominant: an authentic cadence, which only
    /// the return of the other key turns into a half cadence (p. 121).
    fn to_half_cadence(&self, one: &Possible) -> Option<LookBack> {
        let Possible { key, at, phrase, .. } = *one;
        let dominant = triad(key_index(((key / 2 + 7) % 12) as u8, Mode::Major));
        if self.essential(at) & !dominant != 0 {
            return None;
        }
        let rests = |at: usize| self.ranked(at).is_some_and(|heard| heard.has_dominant_triad_of(key));
        let arrival = (phrase..=at).rev().take_while(|&at| rests(at)).last()?;
        let sounding =
            |at: usize| self.slices[at].notes.iter().map(|note| usize::from(pitch_class(note.tpc)));
        let sounds =
            |step: usize| (arrival..=at).flat_map(sounding).any(|class| class == (key / 2 + step) % 12);
        if !sounds(7) || !sounds(11) {
            return None;
        }
        let before = self.before(phrase..=at, key)?;
        let closes = before / 2 == (key / 2 + 7) % 12
            && arrival > phrase
            && self.ranked(arrival - 1).is_some_and(|heard| heard.pulls_to(before));
        if closes || !self.is_told_by((phrase..=at).rev(), key, before) {
            return None;
        }
        let (from, begins) = self.begins(one, arrival, before)?;
        Some(one.stretch(from, arrival, one.last, begins))
    }

    /// The key in which the music was heard before `key`, going back from the end of the slices.
    fn before(&self, slices: impl DoubleEndedIterator<Item = usize>, key: usize) -> Option<usize> {
        slices.rev().find_map(|at| self.ranked(at)?.other_than(key))
    }

    /// Whether of the slices given, the first that tells the two keys apart speaks for `key`.
    fn is_told_by(&self, slices: impl Iterator<Item = usize>, key: usize, before: usize) -> bool {
        tell(slices.map(|at| (at, self.essential(at))), key, before).is_some_and(|(_, is_of_key)| is_of_key)
    }

    /// Where the key begins that its dominant, arriving at the slice `dominant`, makes clear: with the first chord that belongs to it and not to
    /// the key before, after the last that belongs to that one alone; or with the chord before it, if that belongs to both.
    fn begins(&self, one: &Possible, dominant: usize, before: usize) -> Option<(usize, Begins)> {
        let Possible { key, reach, phrase, .. } = *one;
        let is_old = |at: usize| self.ranked(at).is_some_and(|heard| heard.turning(before, key).is_some());
        let reach = if one.before.is_some() { reach.min(dominant) } else { dominant };
        let since = (reach..=dominant).rev().take_while(|&at| !is_old(at)).last()?;
        let (at, chord) = self.turning(since..dominant + 1, key, before)?;
        let shared = |at: usize| {
            self.ranked(at)?
                .first()
                .map(|reading| reading.label.chord())
                .find(|&chord| chords::belongs(chord, key))
        };
        let root = (at > phrase).then(|| shared(at - 1)).flatten().map(|chord| pitch_class(chord.root));
        let is_same = |&at: &usize| root.is_some() && shared(at).map(|chord| pitch_class(chord.root)) == root;
        let from = (phrase..at).rev().take_while(is_same).last().unwrap_or(at);
        Some((from, Begins::Chord { chord, at, before }))
    }

    /// The first chord among the slices that belongs to `key` and not to `before`, and where it is heard.
    fn turning(
        &self,
        mut slices: std::ops::Range<usize>,
        key: usize,
        before: usize,
    ) -> Option<(usize, Chord)> {
        slices.find_map(|at| Some((at, self.ranked(at)?.turning(key, before)?)))
    }

    fn essential(&self, at: usize) -> u16 {
        self.found.essential(self.slices, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};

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
            readings
        };
        stretches_of(slices, now, None, ranked)
    }

    /// The stretches in which the slice `now` lies, where a new group begins at the slice `group`, if any, and `rank` gives the
    /// readings.
    fn stretches_of(
        slices: &[Slice],
        now: usize,
        group: Option<usize>,
        rank: impl Fn(usize) -> Ranked,
    ) -> Vec<LookBack> {
        let keys =
            KeyFits { fits: std::array::from_fn(|key| -(key as f64)), ..KeyFits::of_slices(slices, 0, 0) };
        let basses = slices.iter().map(|slice| slice.bass().map(|note| note.tpc)).collect();
        let groups = (0..slices.len()).map(|at| Some(at) == group).collect();
        let found = LookBacks::new(Arc::new(SegmentsHeard::of(slices)), basses, groups);
        found.leading((slices, now), &keys, &|at| Some(rank(at)))
    }

    #[test]
    fn a_key_begins_at_the_first_chord_that_belongs_to_it_alone() {
        let chord = Chord::new(triad("D", G).root, Quality::Major);
        let begins = Begins::Chord { chord, at: 9, before: C_MAJOR };
        let expected =
            LookBack { key: G_MAJOR, from: 9, arrival: 12, last: 12, by: Arrival::Cadence, begins };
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

    /// Two bars in C, then I in C and V of G, on which the music rests before a new group begins.
    fn resting_on_d(last: &[&'static str]) -> Vec<LookBack> {
        let (c, g): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D"]);
        let rank = |at: usize| match at {
            5 => readings(9),
            1 | 3 => readings(1),
            _ => readings(0),
        };
        stretches_of(&beats(&[c, g, c, g, c, last, c]), 5, Some(6), rank)
    }

    #[test]
    fn a_rest_on_a_dominant_makes_its_key_clear() {
        let found = resting_on_d(&["D", "F#", "A"]);
        assert_eq!(
            (found[0].key, found[0].by, found[0].from, found[0].last),
            (G_MAJOR, Arrival::HalfCadence, 4, 5)
        );
    }

    #[test]
    fn a_rest_on_a_seventh_chord_or_without_the_leading_tone_makes_no_half_cadence() {
        assert_eq!(resting_on_d(&["D", "F#", "A", "C"]), []);
        assert_eq!(resting_on_d(&["D", "A"]), []);
    }
}
