//! Going back from an arrival: where the music makes a key clear, the listener can hear in that key the chords that led there
//! too: "the continuation makes us reinterpret in retrospect" (Aldwell, Schachter and Cadwallader 2019, p. 248).
//!
//! A key is made clear in three ways (`Arrival`). A cadence confirms it. Listeners don't wait for one, though: the chord
//! to reinterpret is likely "the chord just before the first dominant in the new key" (p. 249), and at a modulation to C, "the
//! arrival of the V" is where the chord before "pivots as IV/C" (Lerdahl 2001, p. 203). So the music may also come to rest on the
//! dominant, or the dominant may go to its tonic in any position.
//!
//! These last two are weighed against the key in which the moment is heard first. They count only where:
//! - the notes tell the two keys apart (`tell`): up to the arrival, the last note that only one of them has is the new key's, "the
//!   consistent use of accidentals that distinguish the second key from the first key" (Kostka, Payne and Almén 2023, p. 299), since
//!   the ear has "a tendency to interpret foreign harmonies in terms of a key already established" (Piston and DeVoto 1987, p. 305);
//! - the music doesn't go straight back: where the first tonic to be reached from its dominant afterwards is the old key's, "the ear
//!   will retain the memory of the first key", and "no real modulation has taken place" (p. 227).
//!
//! How far back the key may reach is for the key finding to say (`KeyFits`) where a cadence confirms it: as far as its likeliest
//! account of the music that has the key at the cadence stays in it. That is how the model captures "'revision': changing one's
//! initial interpretation of a segment based on subsequent events" (Temperley 2007, p. 89). There the key begins at "the first chord
//! that seems to be functioning more naturally in the second key than in the first one" (Kostka, Payne and Almén 2023, p. 304).
//! Without a cadence it begins with the chord before that one, if the key has that chord too: "Back up one chord" (p. 304). It goes
//! back past no note of the old key alone, and begins after the last tonic on which the old key has made a cadence.
//!
//! Where the dominant and its tonic are both heard first in the key without going back, no more has to show the key: a chord that
//! leads to that dominant (`led_to`) can be heard in it too, even where the music leaves the key at once (`Arrival::Dominant`). For
//! such a chord, and for one outside the key's scale where the key begins one chord back, the key must have it as `led_to::common_chord`
//! asks.
//!
//! A chord heard as the old key's own tonic keeps that name first. The modulation chapters print both names for such a chord, I in one
//! key and IV in the other, and don't say which to put first (Kostka, Payne and Almén 2023, p. 304). Both stay offered.
//!
//! This only decides which reading is listed first. Whether the music moves to the key or only tonicizes it stays open, and
//! readings in both keys go on being offered.
//!
//! Everything is judged from the readings as they are ranked before the listener goes back from any arrival.

use super::applied_to::{self, AppliedTo};
use super::by_resolution;
use super::chords;
use super::closes::scale;
use super::least_cost::WholeCost;
use super::led_to::{LedTo, Music, Shown, common_chord, keys_having, keys_leading};
use super::preparing;
use super::resolution::essential;
use super::roots_held::RootsHeld;
use super::{KEYS, KeyFits, Moment, SegmentsHeard, compare, groups, key_index, key_name, standings};
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::pitch::{Tpc, pitch_class, tpc_name};
use crate::rules::function::vocabulary::reads_as_diatonic;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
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
    /// The tonic after its dominant or leading-tone chord, in any position, the music going on in the key.
    Resolution,
    /// The tonic after its dominant or leading-tone chord, in the other mode than the one heard before.
    Mode,
    /// The tonic after its dominant or leading-tone chord, both heard first in the key without going back.
    Dominant,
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
    /// With the chord that leads to its dominant, which begins at the slice `at`. The key `before` is that in which the chord is heard
    /// first.
    Leading { at: usize, before: usize },
}

/// The arrival that makes a key clear, and where the key begins because of it, as a finding tells them.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ArrivalAhead {
    /// `cadence`, `half_cadence`, `resolution`, `mode` or `dominant`, as `Arrival` tells them.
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
            Arrival::Resolution => "resolution",
            Arrival::Mode => "mode",
            Arrival::Dominant => "dominant",
        };
        let (begins, chord, turns_at, before) = match self.begins {
            Begins::Chord { chord, at, before } => ("chord", Some(chord), Some(at), Some(before)),
            Begins::Phrase => ("phrase", None, None, None),
            Begins::Cadence => ("cadence", None, None, None),
            Begins::Leading { at, before } => ("leading", None, Some(at), Some(before)),
        };
        let turns_at = turns_at.filter(|&at| at != self.from);
        let chord = chord.into_iter().flat_map(Chord::members).map(tpc_name).collect();
        let before = before.map(|before| key_name(before, near));
        ArrivalAhead { by, arrival: self.arrival, from: self.from, begins, chord, turns_at, before }
    }
}

/// The readings offered at a slice, as they are ranked before the listener goes back from any arrival.
pub struct Ranked {
    readings: Vec<RankedReading>,
    /// What `may_be_in` tells of each key, as a bit set, once asked.
    keys: OnceLock<u32>,
}

struct RankedReading {
    label: Label,
    cost: WholeCost,
    /// Whether it shares the first rank.
    is_first: bool,
}

impl Ranked {
    fn new(readings: Vec<RankedReading>) -> Ranked {
        Ranked { readings, keys: OnceLock::new() }
    }

    pub fn of(moment: &Moment, labels: &[Label]) -> Ranked {
        let standings = standings(moment, labels);
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by(|&a, &b| compare(&standings[a], &standings[b]));
        let ranks = groups(order.iter().map(|&at| &standings[at]));
        let reading = |(&at, rank): (&usize, usize)| RankedReading {
            label: labels[at],
            cost: standings[at][0].cost.expect("the cost of a reading"),
            is_first: rank == 0,
        };
        Ranked::new(order.iter().zip(ranks).map(reading).collect())
    }

    fn first(&self) -> impl Iterator<Item = &RankedReading> {
        self.readings.iter().filter(|reading| reading.is_first)
    }

    /// Whether the tonic triad of the key, in root position, has as little against it as the reading ranked first.
    fn has_tonic_of(&self, key: usize) -> bool {
        let least = self.first().map(|reading| reading.cost.place().0).fold(f64::INFINITY, f64::min);
        self.readings.iter().any(|reading| {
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
        self.readings.iter().any(|reading| {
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
        self.readings.iter().any(|reading| {
            key_of(&reading.label) == key
                && reading.cost.chord <= heard_first + EVEN
                && reading.label.tonicized.is_none()
                && is_meant(&reading.label)
        })
    }

    pub fn labels(&self) -> impl Iterator<Item = &Label> {
        self.readings.iter().map(|reading| &reading.label)
    }

    /// The readings that share the first rank.
    pub fn first_labels(&self) -> impl Iterator<Item = &Label> {
        self.first().map(|reading| &reading.label)
    }

    /// The readings of a chord ranked first in a minor key as a borrowed degree of the major key on the same tonic, such as ♭VI beside VI.
    pub(super) fn borrowed_beside_first(&self) -> impl Iterator<Item = &Label> {
        let is_borrowed = |one: &&Label| {
            one.key.mode == Mode::Major
                // The dominant belongs to both modes, and the tonic of the minor key is no other degree.
                && one.root != one.key.tonic
                && !reads_as_diatonic(one.key, one.chord())
                && self.first_labels().any(|first| {
                    first.key == Key::new(one.key.tonic, Mode::Minor)
                        && first.tonicized.is_none()
                        && (first.chord(), first.bass()) == (one.chord(), one.bass())
                })
        };
        self.readings.iter().map(|reading| &reading.label).filter(is_borrowed)
    }

    /// The readings whose chord is as well heard as that of the reading ranked first.
    pub(super) fn as_heard(&self) -> impl Iterator<Item = &Label> {
        let heard_first = self.first().map(|reading| reading.cost.chord).fold(f64::NEG_INFINITY, f64::max);
        self.readings
            .iter()
            .filter(move |reading| reading.cost.chord <= heard_first + EVEN)
            .map(|one| &one.label)
    }

    /// The readings of the chord of `heard` in its key, over whichever bass. Which note is the bass is a question of its own, so where
    /// the chord is offered over two, neither tells against the other when the chord is named anew.
    pub(super) fn over_each_bass<'a>(&'a self, heard: &'a Label) -> impl Iterator<Item = &'a Label> {
        let is_same = |one: &&Label| Label { inversion: heard.inversion, ..**one } == *heard;
        self.labels().filter(is_same)
    }

    /// The readings of the dominant `heard` in its key, over whichever bass, with its seventh or without. Whether the seventh is part of
    /// the chord is a question of its own too.
    pub(super) fn of_same_dominant<'a>(&'a self, heard: &'a Label) -> impl Iterator<Item = &'a Label> {
        let is_same = |one: &&Label| {
            let (one, other) = (one.chord(), heard.chord());
            let is_on_fifth =
                |chord: Chord| matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
            one == other || one.root == other.root && is_on_fifth(one) && is_on_fifth(other)
        };
        let in_same_key = |one: &&Label| (one.key, one.tonicized) == (heard.key, heard.tonicized);
        self.readings.iter().map(|reading| &reading.label).filter(in_same_key).filter(is_same)
    }

    /// Whether a reading ranked first is in the key on the tonic.
    pub(super) fn is_first_in(&self, (tonic, mode): (u8, Mode)) -> bool {
        self.first_labels().any(|label| key_of(label) == key_index(tonic, mode))
    }

    /// Whether a chord as well heard as the first may still want a name in the key on the tonic: no reading ranked first is in the
    /// key, not every such chord is named in it already, and the key has one of them as one that may lead to its dominant.
    pub(super) fn lacks_names_in(&self, (tonic, mode): (u8, Mode)) -> bool {
        let is_in = |label: &Label| key_of(label) == key_index(tonic, mode);
        let is_named = |heard: &Label| {
            let is_same = |other: &Label| other.chord() == heard.chord() && other.bass() == heard.bass();
            self.readings.iter().any(|one| is_in(&one.label) && is_same(&one.label))
        };
        let key = key_index(tonic, mode);
        let has_any = || self.as_heard().any(|heard| keys_having(heard.chord()) >> key & 1 == 1);
        !self.is_first_in((tonic, mode)) && !self.as_heard().all(is_named) && has_any()
    }

    /// Whether the slice may lie on the way to a dominant of the tonic (`led_to::keys_leading`): a reading ranked first is in its key, or
    /// the key has a chord as well heard.
    pub(super) fn may_be_in(&self, (tonic, mode): (u8, Mode)) -> bool {
        let own = |label: &Label| 1 << key_of(label);
        let keys = *self.keys.get_or_init(|| {
            self.first_labels()
                .map(own)
                .chain(self.as_heard().map(|label| keys_leading(label.chord())))
                .fold(0, |set, keys| set | keys)
        });
        keys >> key_index(tonic, mode) & 1 == 1
    }

    fn has_dominant_triad_of(&self, key: usize) -> bool {
        self.hears(key, |label| is_over(label, 7) && label.quality == Quality::Major)
    }

    /// Whether the tonic triad of the key is heard, in root position or first inversion.
    fn resolves_to(&self, key: usize) -> bool {
        self.hears(key, |label| {
            degree(label) == 0
                && label.inversion < 2
                && matches!(label.quality, Quality::Major | Quality::Minor)
        })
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

    /// Whether a reading ranked first hears the tonic triad of the key, in any position.
    fn is_first_as_tonic_of(&self, key: usize) -> bool {
        self.first().any(|reading| {
            key_of(&reading.label) == key
                && reading.label.tonicized.is_none()
                && degree(&reading.label) == 0
                && matches!(reading.label.quality, Quality::Major | Quality::Minor)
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

pub(super) fn is_triad(quality: Quality) -> bool {
    matches!(quality, Quality::Major | Quality::Minor)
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
    /// The roots that the chords offered at each slice may have.
    roots: Arc<[RootsHeld]>,
    /// Whether a new group is heard to begin at each slice (`group_boundary::begins_group`).
    begins_group: Vec<bool>,
    /// Whether the music has ended.
    is_over: bool,
    /// The pitch classes that sound at each slice other than as passing or neighbour notes, as a bit set.
    essential: Vec<OnceLock<u16>>,
    /// The readings at each slice, if any are offered there.
    ranked: Vec<OnceLock<Option<Arc<Ranked>>>>,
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
    /// The stretch that leads to it, if it is a cadence and heard, once it is asked for.
    cadence: OnceLock<Option<LookBack>>,
}

/// The music heard, with the readings at each slice.
struct Listening<'a, R> {
    slices: &'a [Slice],
    found: &'a LookBacks,
    rank: &'a R,
}

impl LookBacks {
    pub fn new(
        segments: Arc<SegmentsHeard>,
        (basses, roots): (Vec<Option<Tpc>>, Arc<[RootsHeld]>),
        (begins_group, is_over): (Vec<bool>, bool),
    ) -> LookBacks {
        LookBacks {
            segments,
            essential: basses.iter().map(|_| OnceLock::new()).collect(),
            ranked: basses.iter().map(|_| OnceLock::new()).collect(),
            by_arrival: basses.iter().map(|_| OnceLock::new()).collect(),
            basses,
            roots,
            begins_group,
            is_over,
        }
    }

    /// The stretches in which the slice `now` lies, in the order of their arrivals, where `rank` ranks the readings at a slice, if
    /// any are offered there. None are given where they would change nothing: where `keys`, the finding at that slice before
    /// going back, puts first the key of each.
    pub fn leading(
        &self,
        (slices, now): (&[Slice], usize),
        keys: &KeyFits,
        rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
    ) -> Vec<LookBack> {
        let music = &Listening { slices, found: self, rank };
        let is_phrase = |&at: &usize| slices[at].phrase == slices[now].phrase;
        // An arrival before the moment matters while a key has all the notes heard since.
        let mut since = 0;
        let matters = |&at: &usize| {
            since |= self.essential(slices, at + 1);
            (0..KEYS).any(|key| since & !(scale(key) | triad(key)) == 0)
        };
        let earlier: Vec<usize> = (0..now).rev().take_while(is_phrase).take_while(matters).collect();
        let arrivals = earlier.into_iter().rev().chain((now..slices.len()).take_while(is_phrase));
        let possible: Vec<&Possible> = arrivals
            .flat_map(|at| self.possible(slices, at))
            .filter(|one| (one.earliest() <= now || one.at == now) && now <= one.last)
            .collect();
        let heard = |rival: Option<usize>| {
            let heard = move |one: &&Possible| music.look_back(one, now, rival);
            let holds = move |stretch: &LookBack| (stretch.from..=stretch.last).contains(&now);
            possible
                .iter()
                .filter(move |one| rival.is_some() || !keys.is_first_by_fit(one.key))
                .filter_map(heard)
                .filter(holds)
        };
        let mut leading: Vec<LookBack> = heard(None).collect();
        // Once a key is put first, the key that came first until now must hold its own against it.
        if let Some(rival) = leading.first().map(|stretch| stretch.key) {
            leading = heard(Some(rival)).collect();
            leading.sort_by_key(|stretch| (stretch.arrival, stretch.key));
        }
        let is_open = |key| !keys.is_first_by_fit(key) && leading.iter().all(|one| one.key != key);
        let before_dominants = self.before_dominants(music, now, is_open);
        leading.extend(before_dominants);
        // Where the tonic tells the mode, it is no tonic in the other mode.
        let told: Vec<(usize, usize)> = leading
            .iter()
            .filter(|stretch| stretch.by == Arrival::Mode)
            .map(|stretch| (parallel(stretch.key), stretch.arrival))
            .collect();
        leading.retain(|stretch| !told.contains(&(stretch.key, stretch.arrival)));
        leading
    }

    /// The stretches in which the chord ranked first at the slice `now` leads to a dominant that goes to its tonic, both ranked first
    /// in their key, where that key has the chord too, one for each key that `is_open` lets in. The tonic of the key in which the
    /// chord is heard first keeps its name.
    fn before_dominants(
        &self,
        music: &Listening<impl Fn(usize) -> Option<Arc<Ranked>>>,
        now: usize,
        is_open: impl Fn(usize) -> bool,
    ) -> Vec<LookBack> {
        let Some(heard) = music.ranked(now) else { return vec![] };
        // For each key that may take the chord in, the key in which the chord is heard first.
        let before: [Option<usize>; KEYS] = std::array::from_fn(|key| {
            let before = heard.other_than(key).filter(|_| is_open(key))?;
            let is_common = |label| common_chord(label, before, key).is_some();
            (!heard.is_first_as_tonic_of(before) && heard.first_labels().any(is_common)).then_some(before)
        });
        if before.iter().all(Option::is_none) {
            return vec![];
        }
        let mut found: Vec<LookBack> = Vec::new();
        let led = self.music(music.slices, |at| music.ranked(at)).resolved(now, |key| before[key].is_some());
        for led in led {
            let key = key_index(pitch_class(led.key.tonic), led.key.mode);
            let (Some(before), Shown::Tonic(arrival)) = (before[key], led.shown) else { continue };
            if found.iter().all(|one| one.key != key) {
                let begins = Begins::Leading { at: led.dominant, before };
                found.push(LookBack { key, from: now, arrival, last: now, by: Arrival::Dominant, begins });
            }
        }
        found
    }

    /// The names of the chords heard at the slice `now` in the keys to whose dominants they lead (`led_to`), where `rank` ranks the
    /// readings at another slice, if any are offered there, and `own` are those at `now` (`ranked_beside`). Only the names that
    /// `is_wanted` are looked for.
    pub fn led_to(
        &self,
        (slices, now): (&[Slice], usize),
        own: Option<&Ranked>,
        rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
        is_wanted: &impl Fn(&Label) -> bool,
    ) -> Vec<(Label, Label, LedTo)> {
        self.music(slices, self.ranked_beside((now, own), rank)).names(now, is_wanted)
    }

    /// The names of the chords heard at the slice `now` as applied to the chords that they go to, in the keys in which those are heard
    /// first (`applied_to`), where `rank`, `own` and `is_wanted` are as for `led_to`.
    pub fn applied_to(
        &self,
        (slices, now): (&[Slice], usize),
        own: Option<&Ranked>,
        rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
        is_wanted: &impl Fn(&Label) -> bool,
    ) -> Vec<(Label, Label, AppliedTo)> {
        let rank = self.ranked_beside((now, own), rank);
        applied_to::Music { slices, roots: &self.roots, rank, known: self.known() }.names(now, is_wanted)
    }

    /// The names of the chords heard at the slice `now` that sound like others, by the chords that they go to (`by_resolution`), where
    /// `rank` and `own` give the readings as for `led_to`.
    pub fn by_resolution(
        &self,
        (slices, now): (&[Slice], usize),
        own: Option<&Ranked>,
        rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
    ) -> Vec<(Label, Label, AppliedTo)> {
        by_resolution::names((slices, &self.roots), now, &self.ranked_beside((now, own), rank))
    }

    /// The readings at each slice, if any are offered there: `own` at the slice `now`, and at another those that `rank` ranks. Those of
    /// `now` aren't kept for other moments, since they may come from another pool than the one readings are offered from.
    fn ranked_beside<'a>(
        &'a self,
        (now, own): (usize, Option<&'a Ranked>),
        rank: &'a impl Fn(usize) -> Option<Arc<Ranked>>,
    ) -> impl Fn(usize) -> Option<&'a Ranked> {
        move |at| match at == now {
            true => own,
            false => self.ranked[at].get_or_init(|| rank(at)).as_deref(),
        }
    }

    /// The music as `led_to` reads it, where `rank` gives the readings at a slice.
    fn music<'a, R: Fn(usize) -> Option<&'a Ranked>>(
        &'a self,
        slices: &'a [Slice],
        rank: R,
    ) -> Music<'a, R, impl Fn(usize) -> Option<Option<&'a Ranked>>> {
        let Self { basses, begins_group, is_over, .. } = self;
        Music { slices, basses, begins_group, is_over: *is_over, rank, known: self.known() }
    }

    /// The readings at a slice, if any are offered there, where they have been ranked already.
    fn known<'a>(&'a self) -> impl Fn(usize) -> Option<Option<&'a Ranked>> {
        |at| self.ranked[at].get().map(Option::as_deref)
    }

    /// The names of the chords heard at the slice `now` that prepare an applied dominant (`preparing`), where `rank` ranks the readings
    /// at a slice, if any are offered there.
    pub fn preparing(
        &self,
        (slices, now): (&[Slice], usize),
        own: Option<&Ranked>,
        rank: &impl Fn(usize) -> Option<Arc<Ranked>>,
        is_wanted: &impl Fn(&Label) -> bool,
    ) -> Vec<(Label, Label, AppliedTo)> {
        preparing::names((slices, &self.roots), now, &self.ranked_beside((now, own), rank), is_wanted)
    }

    /// The arrivals that could be heard at the slice `at`.
    fn possible(&self, slices: &[Slice], at: usize) -> &[Possible] {
        self.by_arrival[at].get_or_init(|| {
            let is_phrase = |other: &usize| slices[*other].phrase == slices[at].phrase;
            let phrase = (0..at).rev().take_while(is_phrase).last().unwrap_or(at);
            let possible = |(key, by, last): (usize, Arrival, usize)| {
                let entered = self.segments.entered(at, key).filter(|(entered, _)| *entered > phrase);
                let (reach, before) = entered.map_or((phrase, None), |(reach, before)| (reach, Some(before)));
                Possible { key, by, at, reach, phrase, last, before, cadence: OnceLock::new() }
            };
            let cadences = self.cadences(slices, at).map(|key| (key, Arrival::Cadence, at));
            let half = self.half_cadences(slices, at).map(|(key, last)| (key, Arrival::HalfCadence, last));
            let resolutions =
                self.resolutions(slices, at).map(|(key, last)| (key, Arrival::Resolution, last));
            cadences.chain(half).chain(resolutions).map(possible).collect()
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

    /// The keys whose tonic could be reached at the slice, on a beat, from their dominant or leading-tone chord, the leading tone
    /// sounding on the beat before; each with the last slice before a note that the key lacks.
    fn resolutions(&self, slices: &[Slice], at: usize) -> impl Iterator<Item = (usize, usize)> {
        let is_placed = goes_on(slices, at) && slices[at].metric_level >= BEAT_LEVEL;
        let (before, here) = if is_placed {
            let (first, end) = unit(slices, at - 1, BEAT_LEVEL).window();
            let before = (first..end.min(at)).map(|slice| self.heard(slices, slice));
            (before.fold(0, |all, notes| all | notes), self.heard(slices, at))
        } else {
            (0, 0)
        };
        let keys = (0..KEYS).filter(move |key| holds(here, key / 2) && holds(before, key / 2 + 11));
        keys.map(move |key| {
            let is_foreign = |&next: &usize| self.essential(slices, next) & !(scale(key) | triad(key)) != 0;
            (key, (at..slices.len()).find(is_foreign).unwrap_or(slices.len()).max(at + 1) - 1)
        })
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

/// The notes that the chords of a key use: in minor, those of its harmonic scale and the lowered seventh.
fn notes_of(key: usize) -> u16 {
    if key.is_multiple_of(2) { scale(key) } else { scale(key) | 1 << ((key / 2 + 10) % 12) }
}

/// The major key whose tonic triad is the dominant of `key`.
fn dominant_of(key: usize) -> usize {
    (key / 2 + 7) % 12 * 2
}

/// The key on the same tonic in the other mode.
pub(super) fn parallel(key: usize) -> usize {
    key ^ 1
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

impl<'a, R: Fn(usize) -> Option<Arc<Ranked>>> Listening<'a, R> {
    fn ranked(&self, at: usize) -> Option<&'a Ranked> {
        self.found.ranked[at].get_or_init(|| (self.rank)(at)).as_deref()
    }

    /// The stretch that leads to the arrival, if it is heard. All but a cadence are weighed against the key in which the moment `now`
    /// is heard first, or if that is the key itself, against the `rival` that would come before it.
    fn look_back(&self, one: &Possible, now: usize, rival: Option<usize>) -> Option<LookBack> {
        if one.by == Arrival::Cadence {
            return self.to_cadence(one);
        }
        let rival = rival.filter(|&rival| rival != one.key);
        let heard = self.ranked(now)?;
        let before = heard.other_than(one.key).or(rival)?;
        if one.by == Arrival::Resolution && before == parallel(one.key) {
            self.in_mode(one, now)
        } else if heard.is_first_as_tonic_of(before) {
            None
        } else if one.by == Arrival::HalfCadence {
            self.to_half_cadence(one, (before, now))
        } else {
            self.to_resolution(one, (before, now))
        }
    }

    /// The stretch that leads to a cadence: a dominant that goes to its tonic, both in root position.
    fn to_cadence(&self, one: &Possible) -> Option<LookBack> {
        one.cadence.get_or_init(|| self.find_cadence(one)).clone()
    }

    fn find_cadence(&self, one: &Possible) -> Option<LookBack> {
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

    /// The stretch that leads to a half cadence, for the moment `now`, heard first in the key `before`: the music comes to rest on the
    /// key's dominant "as a consonant triad in root position" (Caplin 2024, p. 191).
    fn to_half_cadence(&self, one: &Possible, (before, now): (usize, usize)) -> Option<LookBack> {
        let Possible { key, at, phrase, .. } = *one;
        if self.essential(at) & !triad(dominant_of(key)) != 0
            || !self.is_told_by((phrase..=at).rev(), key, before)
            || now < self.since(one, before, at)
        {
            return None;
        }
        let rests = |at: usize| self.ranked(at).is_some_and(|heard| heard.has_dominant_triad_of(key));
        let arrival = (phrase..=at).rev().take_while(|&at| rests(at)).last()?;
        let sounding =
            |at: usize| self.slices[at].notes.iter().fold(0, |set, note| set | 1 << pitch_class(note.tpc));
        let sounds = (arrival..=at).fold(0, |set, at| set | sounding(at));
        if !holds(sounds, key / 2 + 7) || !holds(sounds, key / 2 + 11) || self.goes_back(one, before) {
            return None;
        }
        let (from, begins) = self.begins(one, (arrival, arrival), before)?;
        Some(one.stretch(from, arrival, one.last, begins))
    }

    /// The stretch that leads to a dominant that goes to its tonic, for the moment `now`, heard first in the key `before`, and on to
    /// where the music shows that it goes on in the key: the next note struck that only one of the two keys has is the key's.
    fn to_resolution(&self, one: &Possible, (before, now): (usize, usize)) -> Option<LookBack> {
        let Possible { key, at, phrase, .. } = *one;
        if !self.is_told_by((phrase..=at).rev(), key, before) || now < self.since(one, before, at) {
            return None;
        }
        let after = self.rest_of_phrase(at).map(|next| (next, self.struck(next)));
        let (confirms, _) = tell(after, key, before).filter(|(_, is_of_key)| *is_of_key)?;
        let last = (unit(self.slices, confirms, BEAT_LEVEL).window().1 - 1).min(one.last);
        if now > last || !self.resolves(key, at) || self.goes_back(one, before) {
            return None;
        }
        let (from, begins) = self.begins(one, (self.dominant(key, at)?, at), before)?;
        Some(one.stretch(from, at, last, begins))
    }

    /// The dominant before a tonic that comes in the other mode than heard first, with that tonic: the two keys "share the same
    /// dominant" (Aldwell, Schachter and Cadwallader 2019, p. 584), so the tonic tells which of them it belongs to. None where
    /// - the last note before the tonic to tell the modes apart is the other mode's: then the new mode only comes with the tonic;
    /// - a major tonic ends the group, or the minor key's notes go on after it: there it is the minor key's, its third raised
    ///   "at the end of a phrase", or in the middle of one "part of an applied chord to IV" (Burstein and Straus 2016, p. 399).
    fn in_mode(&self, one: &Possible, now: usize) -> Option<LookBack> {
        let Possible { key, at, phrase, .. } = *one;
        let other = parallel(key);
        let is_tonic = |&next: &usize| self.found.heard(self.slices, next) & !triad(key) == 0;
        let next =
            (at..self.slices.len()).find(|next| !is_tonic(next) || self.slices[*next].notes.is_empty())?;
        if now >= next || !self.is_told_by((phrase..at).rev(), key, other) {
            return None;
        }
        let ends =
            (at + 1..=next).any(|next| self.found.begins_group[next] || self.slices[next].notes.is_empty());
        let is_raised = || ends || !self.is_told_by(self.rest_of_phrase(next - 1), key, other);
        if key.is_multiple_of(2) && is_raised() || !self.resolves(key, at) {
            return None;
        }
        let chord = self.ranked(at)?.turning(key, other)?;
        let begins = Begins::Chord { chord, at, before: other };
        Some(LookBack { by: Arrival::Mode, ..one.stretch(self.dominant(key, at)?, at, next - 1, begins) })
    }

    /// The slices after this one in its phrase.
    fn rest_of_phrase(&self, at: usize) -> impl Iterator<Item = usize> {
        (at + 1..self.slices.len())
            .take_while(move |&next| self.slices[next].phrase == self.slices[at].phrase)
    }

    /// Whether the dominant or the leading-tone chord of the key goes to its tonic at the slice, the tonic in root position or first
    /// inversion over the bass held.
    fn resolves(&self, key: usize, at: usize) -> bool {
        let is_borne = |bass: Tpc| {
            let class = usize::from(pitch_class(bass));
            holds(triad(key), class) && class != (key / 2 + 7) % 12
        };
        self.found.basses[at].is_none_or(is_borne)
            && self.ranked(at).is_some_and(|heard| heard.resolves_to(key))
            && self.ranked(at - 1).is_some_and(|heard| heard.pulls_to(key))
    }

    /// The first slice of the dominant that goes to the key's tonic at the slice `at`.
    fn dominant(&self, key: usize, at: usize) -> Option<usize> {
        let is_dominant = |at: &usize| self.ranked(*at).is_some_and(|heard| heard.pulls_to(key));
        (0..at)
            .rev()
            .take_while(|before| self.slices[*before].phrase == self.slices[at].phrase)
            .take_while(is_dominant)
            .last()
    }

    /// Whether the music goes straight back to the key `before`: of the two keys, its tonic is the first to be reached from its
    /// dominant after the arrival, with a note since that only it has. A cadence in another key comes before that where the music
    /// moves on instead.
    fn goes_back(&self, one: &Possible, before: usize) -> bool {
        let arrivals = self.rest_of_phrase(one.at).flat_map(|next| self.found.possible(self.slices, next));
        let is_told = |key: usize, other: usize, at: usize| {
            self.is_told_by((one.at + 1..=at).rev(), key, other) && self.resolves(key, at)
        };
        let next = arrivals.filter_map(|next| match next.by {
            Arrival::Cadence if next.key != before => self.to_cadence(next).map(|_| false),
            Arrival::Resolution if next.key == before => is_told(before, one.key, next.at).then_some(true),
            Arrival::Resolution if next.key == one.key => is_told(one.key, before, next.at).then_some(false),
            _ => None,
        });
        next.into_iter().next().unwrap_or(false)
    }

    /// The first slice before the arrival at `to` that could be heard in the key rather than in `before`: after the last note that only
    /// `before` has, and after the last tonic on which `before` has closed.
    fn opens(&self, one: &Possible, before: usize, to: usize) -> usize {
        let since = self.since(one, before, to);
        let is_tonic = |&at: &usize| self.essential(at) & !(triad(before) | triad(parallel(before))) == 0;
        let is_cadence = |&at: &usize| {
            let mut possible = self.found.possible(self.slices, at).iter();
            possible
                .any(|one| one.by == Arrival::Cadence && one.key == before && self.to_cadence(one).is_some())
        };
        // Of the cadences before, only those whose tonic lasts until then matter.
        let first = (one.phrase..since).rev().take_while(is_tonic).last().unwrap_or(since);
        let tonic = (first..=to).rev().find(is_cadence);
        let closed = tonic.and_then(|tonic| (tonic..self.slices.len()).take_while(is_tonic).last());
        closed.map_or(since, |closed| since.max(closed + 1))
    }

    /// The first slice of the phrase after the last note, up to the slice `to`, that only the key `before` has.
    fn since(&self, one: &Possible, before: usize, to: usize) -> usize {
        let is_old = |&at: &usize| {
            let old = self.essential(at) & scale(before) & !notes_of(one.key);
            old != 0 && self.is_spelled_in(at, old, before)
        };
        (one.phrase..=to).rev().find(is_old).map_or(one.phrase, |at| at + 1)
    }

    /// Whether one of the notes of the key, given as pitch classes, is spelled at the slice as the key spells it: in G♯ minor, the
    /// leading tone is F𝄪 and not G♮. True where no reading there tells how the key itself is spelled.
    fn is_spelled_in(&self, at: usize, notes: u16, key: usize) -> bool {
        let labels = self.ranked(at).and_then(|heard| heard.labels().find(|label| key_of(label) == key));
        let is_of_key = |label: &Label| {
            let mut sounding = self.slices[at].notes.iter().map(|note| note.tpc);
            let steps = if key.is_multiple_of(2) { -1..=5 } else { -4..=5 };
            sounding.any(|note| {
                holds(notes, pitch_class(note).into()) && steps.contains(&(note - label.key.tonic))
            })
        };
        labels.is_none_or(is_of_key)
    }

    /// Whether of the slices given, the first that tells the two keys apart speaks for `key`.
    fn is_told_by(&self, slices: impl Iterator<Item = usize>, key: usize, before: usize) -> bool {
        tell(slices.map(|at| (at, self.essential(at))), key, before).is_some_and(|(_, is_of_key)| is_of_key)
    }

    /// Where the key begins whose dominant arrives at the slice `dominant` and makes it clear at the slice `to`: with the first chord
    /// that belongs to it and not to the key before, or with the chord before that one, if it belongs to both.
    fn begins(
        &self,
        one: &Possible,
        (dominant, to): (usize, usize),
        before: usize,
    ) -> Option<(usize, Begins)> {
        let Possible { key, reach, .. } = *one;
        let opens = self.opens(one, before, to);
        let reach = if one.before.is_some() { reach.min(dominant) } else { dominant };
        let (at, chord) = self.turning(opens.max(reach)..to + 1, key, before)?;
        let shared = |at: usize| {
            let heard = self.ranked(at).filter(|heard| !heard.is_first_as_tonic_of(before))?;
            let own = heard.first_labels().map(Label::chord).find(|&chord| chords::belongs(chord, key));
            own.or_else(|| heard.as_heard().find_map(|label| common_chord(label, before, key)))
        };
        let root = (at > opens).then(|| shared(at - 1)).flatten().map(|chord| pitch_class(chord.root));
        let is_same = |&at: &usize| root.is_some() && shared(at).map(|chord| pitch_class(chord.root)) == root;
        let from = (opens..at).rev().take_while(is_same).last().unwrap_or(at);
        Some((from.min(dominant.max(opens)), Begins::Chord { chord, at, before }))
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

    /// The pitch classes struck at the slice, passing and neighbour notes aside.
    fn struck(&self, at: usize) -> u16 {
        let struck = self.slices[at].notes.iter().filter(|note| note.attacked);
        struck.fold(0, |set, note| set | 1 << pitch_class(note.tpc)) & self.essential(at)
    }
}

#[cfg(test)]
pub(super) mod testing {
    use super::*;

    /// The reading given ranked first, and the others with less for them.
    pub fn first_of(labels: &[Label]) -> Ranked {
        let reading = |(at, label): (usize, &Label)| {
            let key = at as f64;
            let cost = WholeCost { chord: 0.0, key, total: key, behind: None, decided_by: None };
            RankedReading { label: *label, cost, is_first: at == 0 }
        };
        Ranked::new(labels.iter().enumerate().map(reading).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::{C, beats, reading};
    use crate::pitch::tpc_from_name;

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
        Ranked::new(match at {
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
        let basses = slices.iter().map(|slice| slice.bass().map(|note| note.tpc)).collect();
        stretches_over(slices, now, basses, group, rank)
    }

    /// Those stretches over the basses given.
    fn stretches_over(
        slices: &[Slice],
        now: usize,
        basses: Vec<Option<Tpc>>,
        group: Option<usize>,
        rank: impl Fn(usize) -> Ranked,
    ) -> Vec<LookBack> {
        let keys =
            KeyFits { fits: std::array::from_fn(|key| -(key as f64)), ..KeyFits::of_slices(slices, 0, 0) };
        let groups = (0..slices.len()).map(|at| Some(at) == group).collect();
        let roots = (0..slices.len()).map(|at| RootsHeld::of(rank(at).labels().copied())).collect();
        let segments = Arc::new(SegmentsHeard::of(slices));
        let found = LookBacks::new(segments, (basses, roots), (groups, true));
        found.leading((slices, now), &keys, &|at| Some(Arc::new(rank(at))))
    }

    #[test]
    fn a_key_begins_at_the_first_chord_that_belongs_to_it_alone() {
        let chord = Chord::new(triad("D", G).root, Quality::Major);
        let begins = Begins::Chord { chord, at: 9, before: C_MAJOR };
        let expected =
            LookBack { key: G_MAJOR, from: 9, arrival: 12, last: 12, by: Arrival::Cadence, begins };
        let mut found = stretches(&turning_to_g(), 10, |_| ());
        found.retain(|stretch| stretch.by == Arrival::Cadence);
        assert_eq!(found, [expected]);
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
            let dominants = readings.readings.iter_mut().filter(|one| one.label == triad("D", G));
            dominants.for_each(|one| one.cost.chord += 1.0);
        };
        assert_eq!(stretches(&turning_to_g(), 11, worse), []);
    }

    #[test]
    fn a_key_without_a_chord_of_its_own_begins_with_the_cadence() {
        let common = |readings: &mut Ranked| {
            let is_foreign = |one: &RankedReading| one.label == reading(C, Some(G), ("D", Quality::Major));
            readings
                .readings
                .iter_mut()
                .filter(|one| is_foreign(one))
                .for_each(|one| one.label = triad("C", C));
        };
        let found = stretches(&turning_to_g(), 12, common);
        assert_eq!((found[0].from, found[0].begins), (12, Begins::Cadence));
    }

    /// Two bars in C, the second ending on vi, which lasts for a beat more, V⁷ of G and I⁶ in G, on beats, then what follows.
    fn resolving_to_g(after: &[&[&'static str]]) -> Vec<Slice> {
        let (c, f, g): (&[&str], &[&str], &[&str]) = (&["C", "E", "G"], &["F", "A", "C"], &["G", "B", "D"]);
        let (a, seventh): (&[&str], &[&str]) = (&["A", "C", "E"], &["D", "F#", "A", "C"]);
        let start: &[&[&str]] = &[c, g, c, g, c, f, g, a, a, seventh, &["B", "D", "G"]];
        beats(&[start, after].concat())
    }

    /// A minor, heard first as vi in C.
    fn sixth() -> Ranked {
        let a_minor = |key| reading(key, None, ("A", Quality::Minor));
        Ranked::new(vec![weighed(a_minor(C), 0.0, 0.0), weighed(a_minor(G), 0.0, 5.0)])
    }

    /// The readings of that music, each heard first in C.
    fn resolving(at: usize) -> Ranked {
        let applied = reading(C, Some(G), ("D", Quality::DominantSeventh));
        match at {
            7 | 8 => sixth(),
            9 => Ranked::new(vec![
                weighed(applied, 0.0, 0.0),
                weighed(reading(G, None, ("D", Quality::DominantSeventh)), 0.0, 5.0),
            ]),
            10 | 11 => Ranked::new(vec![
                weighed(Label { inversion: 1, ..triad("G", C) }, 0.0, 0.0),
                weighed(Label { inversion: 1, ..triad("G", G) }, 0.0, 5.0),
            ]),
            _ => readings(at.min(8)),
        }
    }

    /// The stretches at I⁶ in G after its dominant, with what follows.
    fn resolved(after: &[&[&'static str]]) -> Vec<LookBack> {
        let slices = resolving_to_g(after);
        stretches_of(&slices, 10, None, resolving)
    }

    #[test]
    fn a_dominant_that_resolves_makes_its_key_clear_where_the_music_goes_on_in_it() {
        let found = resolved(&[&["G", "B", "D"], &["D", "F#", "A"]]);
        let chord = Chord::new(triad("D", G).root, Quality::DominantSeventh);
        let begins = Begins::Chord { chord, at: 9, before: C_MAJOR };
        let expected =
            LookBack { key: G_MAJOR, from: 7, arrival: 10, last: 12, by: Arrival::Resolution, begins };
        assert_eq!(found, [expected], "from vi in C, which is ii in G");
    }

    #[test]
    fn the_tonic_of_the_key_before_keeps_its_name_before_a_dominant_that_resolves() {
        let slices = resolving_to_g(&[&["G", "B", "D"], &["D", "F#", "A"]]);
        let heard = |rank: fn(usize) -> Ranked| stretches_of(&slices, 8, None, rank).len();
        let as_tonic = |at: usize| if at == 8 { readings(0) } else { resolving(at) };
        assert_eq!((heard(resolving), heard(as_tonic)), (1, 0));
    }

    #[test]
    fn a_dominant_that_resolves_is_only_applied_where_the_old_key_returns() {
        assert_eq!(resolved(&[&["G", "B", "D", "F"], &["D", "F#", "A"]]), []);
        assert_eq!(resolved(&[&["G", "B", "D"]]), [], "nothing shows that the music goes on in G");
    }

    #[test]
    fn a_dominant_that_resolves_is_only_applied_where_the_old_dominant_resolves_next() {
        let back: &[&[&str]] =
            &[&["D", "F#", "A"], &["G", "B", "D", "F"], &["C", "E", "G"], &["C", "E", "G"]];
        let rank = |at: usize| match at {
            12 => Ranked::new(vec![weighed(reading(C, None, ("G", Quality::DominantSeventh)), 0.0, 0.0)]),
            13.. => readings(0),
            _ => resolving(at),
        };
        assert_eq!(stretches_of(&resolving_to_g(back), 10, None, rank), []);
    }

    /// The keys in which the chord before V⁷ and I of G is heard because of them, where both are heard first in G, the music goes
    /// back to C at once, and the chord has the readings given, the first of them ranked first.
    fn before_the_dominant(chord: &[Label]) -> Vec<LookBack> {
        let rank = |at: usize| match at {
            7 | 8 => testing::first_of(chord),
            9 => testing::first_of(&[reading(G, None, ("D", Quality::DominantSeventh))]),
            10 => testing::first_of(&[Label { inversion: 1, ..triad("G", G) }]),
            _ => readings(0),
        };
        stretches_of(&resolving_to_g(&[&["F", "A", "C"], &["C", "E", "G"]]), 8, None, rank)
    }

    #[test]
    fn a_chord_is_heard_in_the_key_of_the_dominant_and_tonic_after_it_though_the_music_leaves_it() {
        let begins = Begins::Leading { at: 9, before: C_MAJOR };
        let expected =
            LookBack { key: G_MAJOR, from: 8, arrival: 10, last: 8, by: Arrival::Dominant, begins };
        assert_eq!(before_the_dominant(&[reading(C, None, ("A", Quality::Minor))]), [expected]);
    }

    #[test]
    fn the_tonic_of_the_key_before_keeps_its_name_before_a_dominant_heard_in_its_key() {
        assert_eq!(before_the_dominant(&[triad("C", C)]), []);
    }

    #[test]
    fn a_six_four_before_a_dominant_keeps_its_name() {
        let a_minor = reading(C, None, ("A", Quality::Minor));
        assert_eq!(before_the_dominant(&[Label { inversion: 2, ..a_minor }]), []);
    }

    #[test]
    fn a_chord_applied_to_the_dominant_after_it_keeps_its_name() {
        assert_eq!(before_the_dominant(&[reading(C, Some(("D", Mode::Minor)), ("A", Quality::Major))]), []);
    }

    #[test]
    fn a_chord_heard_in_the_parallel_key_keeps_its_name_before_a_dominant() {
        assert_eq!(
            before_the_dominant(&[reading(("G", Mode::Minor), None, ("A", Quality::HalfDiminishedSeventh))]),
            []
        );
    }

    /// Where the dominant is heard first in C, the key also goes back over the chord before it: over E♭ major, borrowed in G, but not
    /// over it as a six-four.
    #[test]
    fn a_key_goes_back_over_a_chord_outside_its_scale_that_it_has() {
        let from = |inversion| {
            let borrowed = Label { inversion, ..triad("Eb", C) };
            let rank =
                |at: usize| if at == 7 || at == 8 { testing::first_of(&[borrowed]) } else { resolving(at) };
            let slices = resolving_to_g(&[&["G", "B", "D"], &["D", "F#", "A"]]);
            stretches_of(&slices, 10, None, rank)[0].from
        };
        assert_eq!((from(0), from(2)), (7, 9));
    }

    #[test]
    fn a_tonic_over_the_held_fifth_of_its_key_makes_no_key_clear() {
        let slices = resolving_to_g(&[&["G", "B", "D"], &["D", "F#", "A"]]);
        let over_d = |at: usize| {
            (at == 10).then(|| tpc_from_name("D")).flatten().or(slices[at].bass().map(|note| note.tpc))
        };
        let basses = (0..slices.len()).map(over_d).collect();
        assert_eq!(stretches_over(&slices, 10, basses, None, resolving), []);
    }

    /// D is reached from its dominant in root position, and then the music turns to G, whose dominant it would be.
    #[test]
    fn a_tonic_just_reached_from_its_dominant_stays_one() {
        const D: (&str, Mode) = ("D", Mode::Major);
        let (d, a, g): (&[&str], &[&str], &[&str]) = (&["D", "F#", "A"], &["A", "C#", "E"], &["G", "B", "D"]);
        let (seventh, c): (&[&str], &[&str]) = (&["D", "F#", "A", "C"], &["C", "E", "G"]);
        let five_of_four = reading(D, Some(G), ("D", Quality::DominantSeventh));
        let rank = |at: usize| {
            Ranked::new(match at {
                1 | 3 => vec![weighed(triad("A", D), 0.0, 0.0)],
                5 => vec![
                    weighed(five_of_four, 0.0, 0.0),
                    weighed(reading(G, None, ("D", Quality::DominantSeventh)), 0.0, 5.0),
                ],
                6 | 8 => vec![weighed(triad("G", D), 0.0, 0.0), weighed(triad("G", G), 0.0, 5.0)],
                7 => vec![weighed(triad("C", G), 0.0, 0.0)],
                _ => vec![weighed(triad("D", D), 0.0, 0.0), weighed(triad("D", G), 0.0, 5.0)],
            })
        };
        let slices = beats(&[d, a, d, a, d, seventh, g, c, g]);
        let from = |now: usize| {
            let mut found = stretches_of(&slices, now, None, rank);
            found.retain(|stretch| (stretch.key, stretch.by) == (G_MAJOR, Arrival::Resolution));
            found.first().map(|stretch| stretch.from)
        };
        assert_eq!(from(4), None, "I in D after V");
        assert_eq!(from(5), Some(5), "the seventh makes it V⁷ in G");
    }

    /// A bar in C, then the chord given and V of G, on which the music rests before a new group begins.
    fn resting_after(fifth: (&[&'static str], fn() -> Ranked), last: &[&'static str]) -> Vec<LookBack> {
        let (c, g): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D"]);
        let rank = |at: usize| match at {
            5 => readings(9),
            4 => fifth.1(),
            1 | 3 => readings(1),
            _ => readings(0),
        };
        stretches_of(&beats(&[c, g, c, g, fifth.0, last, c]), 5, Some(6), rank)
    }

    fn resting_on_d(last: &[&'static str]) -> Vec<LookBack> {
        resting_after((&["A", "C", "E"], sixth), last)
    }

    #[test]
    fn a_rest_on_a_dominant_makes_its_key_clear() {
        let found = resting_on_d(&["D", "F#", "A"]);
        assert_eq!(
            (found[0].key, found[0].by, found[0].from, found[0].last),
            (G_MAJOR, Arrival::HalfCadence, 4, 5),
            "from vi in C, which is ii in G"
        );
    }

    #[test]
    fn a_key_begins_after_the_tonic_of_the_key_before() {
        let found = resting_after((&["C", "E", "G"], || readings(0)), &["D", "F#", "A"]);
        assert_eq!(found[0].from, 5);
    }

    #[test]
    fn a_rest_on_a_seventh_chord_or_without_the_leading_tone_makes_no_half_cadence() {
        assert_eq!(resting_on_d(&["D", "F#", "A", "C"]), []);
        assert_eq!(resting_on_d(&["D", "A"]), []);
    }

    /// F major and G⁷ go to C major where C minor was heard, and on to another chord in C major: G⁷ was V⁷ in C major.
    #[test]
    fn the_tonic_tells_the_mode_of_the_dominant_before_it() {
        const C_MINOR: (&str, Mode) = ("C", Mode::Minor);
        let (minor, seventh): (&[&str], &[&str]) = (&["C", "Eb", "G"], &["G", "B", "D", "F"]);
        let (major, four): (&[&str], &[&str]) = (&["C", "E", "G"], &["F", "A", "C"]);
        let five = |key| reading(key, None, ("G", Quality::DominantSeventh));
        let one = |key, quality| reading(key, None, ("C", quality));
        let rank = |at: usize| match at {
            1 | 3 => Ranked::new(vec![weighed(five(C_MINOR), 0.0, 0.0), weighed(five(C), 0.0, 5.0)]),
            4 => Ranked::new(vec![
                weighed(one(C_MINOR, Quality::Major), 0.0, 0.0),
                weighed(one(C, Quality::Major), 0.0, 5.0),
            ]),
            _ => Ranked::new(vec![weighed(one(C_MINOR, Quality::Minor), 0.0, 0.0)]),
        };
        let stretches = |before, after, group| {
            let slices = beats(&[minor, seventh, before, seventh, major, after]);
            let mut found = stretches_of(&slices, 3, group, rank);
            found.retain(|stretch| stretch.by == Arrival::Mode);
            found.iter().map(|stretch| (stretch.key, stretch.from, stretch.last)).collect::<Vec<_>>()
        };
        assert_eq!(stretches(four, four, None), [(C_MAJOR, 3, 4)]);
        assert_eq!(stretches(minor, four, None), [], "the major mode only comes with its tonic");
        assert_eq!(
            stretches(four, four, Some(5)),
            [],
            "the raised third of the minor key, at the end of a group"
        );
        assert_eq!(stretches(four, &["F", "Ab", "C"], None), [], "V/iv in the minor key");
    }
}
