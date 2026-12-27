//! How a key came to stand as it does in the interpretations that lead to a reading (docs/design/explanations.md).
//!
//! The search keeps the keys of every hypothesis, but not why they changed. An account calls the step that changed them
//! (`KeysNow::hear`) again, on the keys kept at the slice before and the notes, and reads the changes it makes. It follows
//! each hypothesis back through its parent and the pasts merged into it, along the possibilities that lead to the key as
//! it stands, to the events that brought the key in or established it. Where a step called again doesn't give the keys
//! that the search kept, there is no account but an error (`Differs`).
//!
//! What is found for each place of a key in a hypothesis is kept (`Came`), and the answer for several is put together from
//! those of each. So a moment follows only the ways that no moment before it has, and the accounts of a whole piece follow
//! each way once.

pub mod came;

use crate::engine::fast_hash::FastHashMap;
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::search::listener::keys::NamedIn;
use crate::memory::key::KeyMemory;
use crate::memory::key::play::by_all::{HeardByAll, SettledForAll, SettledWith};
use crate::memory::key::play::change::{Change, SettledBy};
use crate::memory::key::play::{Heeded, KeysNow, Locals, Tonicized};
use crate::pitch::Tpc;
use crate::rules::grounds::ChordHeld;
use crate::rules::key::given_up::{Left, StatedChord};
use crate::rules::key::in_play::{Lead, RaisedSixth, Signed, lead_of};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use came::{Found, Step};
use std::sync::{Arc, Mutex, PoisonError};

/// An event that brought a key in or established it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    /// The slice at which it was heard.
    pub at: usize,
    pub key: Key,
    /// The key established before it.
    pub held: Key,
    /// The chord in which it was heard, where the event reads one that an interpretation holds.
    pub heard: Option<ChordHeld>,
    pub by: By,
}

impl KeyEvent {
    /// Orders events by when they were heard and in which chord, and those of one chord in a fixed order.
    fn place(&self) -> (usize, usize, String) {
        (self.at, self.heard.map_or(0, |heard| heard.start), format!("{self:?}"))
    }
}

/// What an event was, with what the step that decided it found.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum By {
    /// The key is one of those possible from the start of the music.
    Start,
    /// A sign brought it in as a local key.
    Sign(Signed, Option<ChordHeld>),
    /// A sign settled the opening reading on it, in this interpretation or, where `for_all`, in another, for every one.
    Settled { by: SettledBy, dominant: Option<ChordHeld>, for_all: bool },
    /// It was settled with the keys that signs settled there, as the key on whose tonic the music opened.
    /// The sign that settled the first of those keys is given.
    SettledAsOpeningTonic { beside: Box<KeyEvent> },
    /// A cadence in it arrived.
    Cadence(Option<ChordHeld>),
    /// A new group began after a cadence in it, the event given, which confirmed it.
    Confirmed { cadence: Box<KeyEvent> },
    /// Every interpretation gave up the key held for it, at a chord that the notes state.
    TookOver { why: Left, stated: StatedChord },
}

/// How a key stands in an interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stands {
    /// Possible from the start, and settled by no sign.
    Opening,
    /// The key held.
    Established,
    /// A local key beside the key held.
    Local,
}

/// How the key on a tonic stands in the interpretations among those asked about that hold it alike, and the latest events by
/// which it came to stand so.
#[derive(Clone, Debug)]
pub struct KeyStanding {
    /// How many interpretations hold it so.
    pub count: usize,
    /// The key held, or the opening reading.
    pub established: Key,
    /// The key on the tonic and how it stands, or none where it is not in play.
    pub stands: Option<(Key, Stands)>,
    /// Why the first of them may name its chord in the key it does, and the slice at which that was decided.
    pub named: (NamedIn, usize),
    /// That key.
    pub names: Key,
    pub latest: Latest,
    /// Where the latest events brought a local key in in the other mode: the chord at which it turned to this one.
    pub turned: Option<KeyTurn>,
}

/// A chord at which a local key turned to its other mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyTurn {
    pub at: usize,
    pub to: Key,
    pub heard: ChordHeld,
}

/// The latest events by which a key came to stand as it does, over all the ways that lead to some interpretations.
#[derive(Clone, Debug, Default)]
pub struct Latest {
    /// The events, all heard at one slice, in the chords in which interpretations heard them.
    pub events: Arc<Vec<KeyEvent>>,
    /// Whether on some other way the key stood so before them.
    pub stood_before: bool,
}

impl Latest {
    /// The one of them to tell: the last, in the chord that began last.
    pub fn told(&self) -> Option<&KeyEvent> {
        self.events.iter().max_by_key(|event| (event.at, event.heard.map(|heard| heard.start)))
    }
}

/// A step called again gave other keys than the search kept for a hypothesis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Differs {
    pub slice: usize,
    pub hypothesis: KeyHypothesisId,
}

impl std::error::Error for Differs {}

impl std::fmt::Display for Differs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Differs { slice, hypothesis } = self;
        write!(
            f,
            "the step at slice {slice}, called again, does not give the keys that the search kept for hypothesis {}",
            hypothesis.0
        )
    }
}

/// A place among the keys that a hypothesis holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Place {
    Established,
    Local(Key, Tonicized),
    /// That a cadence in the local tonic has arrived and is still open.
    Cadence,
}

type Held = (KeyHypothesisId, Place);

/// A new group that confirmed a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Confirmation {
    at: usize,
    key: Key,
    instead_of: Key,
}

impl Confirmation {
    /// Puts the confirmations of one answer in one order, however they were met.
    fn order(&self) -> impl Ord + use<> {
        let Confirmation { at, key, instead_of } = *self;
        (at, (key.tonic, key.mode as u8), (instead_of.tonic, instead_of.mode as u8))
    }
}

/// Where a key's place after a slice comes from on one way there.
enum From {
    /// It stood there before the slice.
    Before(Held),
    By(KeyEvent),
    /// A new group confirmed the key, after the cadence open before it.
    Confirmed(Confirmation, Held),
}

/// The keys after a slice heard again, with what it did to them.
type HeardAgain = (KeysNow, Heeded<Vec<Change>>);

/// A slice heard again after one hypothesis of the slice before.
struct Way {
    from: KeyHypothesisId,
    chord: ChordHeld,
    heard: Arc<HeardAgain>,
}

/// Where the local key in a place turned to the mode it is held in there.
enum Turning {
    /// At the slice of the place.
    Here(KeyTurn),
    /// Before it, if at all, on the way to these places.
    Before(Vec<Held>),
}

/// All that the keys after a slice follow from, besides the notes.
type MadeOf = (KeysNow, u32, Chord, Tpc, u8);
/// The steps heard again at one slice, each once for all the hypotheses that it is the same for.
type Steps = FastHashMap<MadeOf, Arc<HeardAgain>>;

/// The accounts of the keys of one search. Several moments may be asked about at once.
pub struct KeyAccounts<'a> {
    layers: &'a Layers,
    slices: &'a [Slice],
    /// What has been found for the places asked about and those that they came from.
    found: Mutex<Found>,
}

impl<'a> KeyAccounts<'a> {
    pub fn new(layers: &'a Layers, slices: &'a [Slice]) -> KeyAccounts<'a> {
        KeyAccounts { layers, slices, found: Mutex::default() }
    }

    pub fn layers(&self) -> &'a Layers {
        self.layers
    }

    /// All the slices of the music, past those heard at any moment asked about.
    pub fn slices(&self) -> &'a [Slice] {
        self.slices
    }

    /// Returns how the key on `tonic` stands in the hypotheses given, with the events by which it came to.
    pub fn of(&self, hypotheses: &[KeyHypothesisId], tonic: Tpc) -> Result<Vec<KeyStanding>, Differs> {
        let mut found: Vec<(KeyStanding, Vec<Held>)> = Vec::new();
        for &hypothesis in hypotheses {
            let play = self.keys(hypothesis).play;
            let (stands, places) = self.stands(hypothesis, tonic);
            let is_alike = |(standing, _): &&mut (KeyStanding, Vec<Held>)| {
                (standing.established, standing.stands) == (play.established, stands)
            };
            match found.iter_mut().find(is_alike) {
                Some((standing, held)) => {
                    standing.count += 1;
                    held.extend(places);
                }
                None => {
                    let ((_, named), _) = self.layers.reasons[hypothesis.0 as usize];
                    let named = (named, self.slice_of(hypothesis));
                    let established = play.established;
                    found.push((
                        KeyStanding {
                            count: 1,
                            established,
                            stands,
                            named,
                            names: self.layers.segment(hypothesis).function.key,
                            latest: Latest::default(),
                            turned: None,
                        },
                        places,
                    ));
                }
            }
        }
        let tell = |(standing, held): (KeyStanding, Vec<Held>)| {
            let latest = self.latest(&held)?;
            let turned = match (standing.stands, latest.told()) {
                (Some((key, Stands::Local)), Some(event)) if event.key.mode != key.mode => {
                    self.turned(held, event)?
                }
                _ => None,
            };
            Ok(KeyStanding { latest, turned, ..standing })
        };
        found.into_iter().map(tell).collect()
    }

    /// The key on a tonic and how it stands in a hypothesis, with its places there.
    fn stands(&self, hypothesis: KeyHypothesisId, tonic: Tpc) -> (Option<(Key, Stands)>, Vec<Held>) {
        let play = self.keys(hypothesis).play;
        if play.established.tonic == tonic {
            let stands = if play.opening { Stands::Opening } else { Stands::Established };
            return (Some((play.established, stands)), vec![(hypothesis, Place::Established)]);
        }
        let locals = play.locals.each().filter_map(|(key, stage)| Some((key?, stage)));
        let locals: Vec<(Key, Tonicized)> = locals.filter(|(key, _)| key.tonic == tonic).collect();
        let named = self.layers.segment(hypothesis).function.key;
        let local = locals.iter().find(|(key, _)| *key == named).or(locals.first());
        let Some(&(key, _)) = local else { return (None, vec![]) };
        // The key may be possible in both modes. Only what brought it in in this one is its own.
        let own = locals.iter().filter(|(other, _)| *other == key);
        let places = own.map(|&(key, stage)| (hypothesis, Place::Local(key, stage)));
        (Some((key, Stands::Local)), places.collect())
    }

    /// Returns the latest chord at which the local key in some places turned to the mode it is held in there, on the ways back
    /// to the event given, one of their latest. What is found for each place is kept, so that each way is followed once.
    fn turned(&self, places: Vec<Held>, event: &KeyEvent) -> Result<Option<KeyTurn>, Differs> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let event = found.number_of(event);
        let mut followed: Vec<(Held, Turning)> = Vec::new();
        let mut now = places.clone();
        while let Some(at) = now.iter().map(|&(id, _)| self.slice_of(id)).max() {
            now.sort_unstable_by_key(|&(id, place)| (id.0, place));
            now.dedup();
            let (of_slice, mut before): (Vec<Held>, Vec<Held>) =
                now.into_iter().partition(|&(id, _)| self.slice_of(id) == at);
            let mut steps = Steps::default();
            for held in of_slice {
                if found.turn_of(held, event).is_some() {
                    continue;
                }
                let turning = self.turning(held, event, (&mut steps, &mut found))?;
                if let Turning::Before(places) = &turning {
                    before.extend(places);
                }
                followed.push((held, turning));
            }
            now = before;
        }
        for (held, turning) in followed.into_iter().rev() {
            let turn = match turning {
                Turning::Here(turn) => Some((turn, held)),
                Turning::Before(places) => found.last_turn(&places, event),
            };
            found.keep_turn(held, event, turn);
        }
        Ok(found.last_turn(&places, event).map(|(turn, _)| turn))
    }

    /// Returns whether the local key in a place turned to its mode at the place's own slice, on a way back to the event of the
    /// number given, or the places before it from which such ways come.
    fn turning(
        &self,
        (id, place): Held,
        event: u32,
        (steps, found): (&mut Steps, &mut Found),
    ) -> Result<Turning, Differs> {
        let mut before = Vec::new();
        let Place::Local(to, stage) = place else { return Ok(Turning::Before(before)) };
        let at = self.slice_of(id);
        for way in &self.ways(id, steps)? {
            let turn = KeyTurn { at, to, heard: way.chord };
            for from in self.local_by(way, at, (to, stage)) {
                match from {
                    From::By(heard) if found.number_of(&heard) == event => return Ok(Turning::Here(turn)),
                    From::Before(held) => {
                        self.find(&[held], found)?;
                        if !found.came_by(held, event) {
                            continue;
                        }
                        if matches!(held.1, Place::Local(key, _) if key.mode != to.mode) {
                            return Ok(Turning::Here(turn));
                        }
                        before.push(held);
                    }
                    _ => {}
                }
            }
        }
        Ok(Turning::Before(before))
    }

    /// Returns the hypotheses with which the last chord of those given began, on every way to them.
    pub fn beginnings(&self, hypotheses: &[KeyHypothesisId]) -> Vec<KeyHypothesisId> {
        let mut begun = Vec::new();
        let mut now = hypotheses.to_vec();
        while !now.is_empty() {
            let mut before = Vec::new();
            for id in now {
                let chord = self.layers.segment(id).heard.chord;
                let (goes_on, _): (Vec<_>, Vec<_>) = self.before(id).into_iter().partition(|&from| {
                    self.goes_on(id, from) && self.layers.segment(from).heard.chord == chord
                });
                if goes_on.is_empty() {
                    begun.push(id);
                }
                before.extend(goes_on);
            }
            before.sort_unstable_by_key(|id| id.0);
            before.dedup();
            now = before;
        }
        begun.sort_unstable_by_key(|id| id.0);
        begun.dedup();
        begun
    }

    /// Hears every step that leads to a hypothesis again, and checks that it gives the keys kept for it.
    pub fn check(&self, hypothesis: KeyHypothesisId) -> Result<(), Differs> {
        self.ways(hypothesis, &mut Steps::default()).map(|_| ())
    }

    fn keys(&self, hypothesis: KeyHypothesisId) -> KeysNow {
        self.layers.key_memory.keys_now(hypothesis).expect("the search keeps the keys of every hypothesis")
    }

    /// The slice at which a hypothesis was stored.
    pub fn slice_of(&self, hypothesis: KeyHypothesisId) -> usize {
        let starts = &self.layers.key.slice_starts;
        starts.partition_point(|&start| start <= hypothesis.0).saturating_sub(1)
    }

    /// The hypotheses of the slice before that lead to a hypothesis: its parent and the pasts merged into it; none at the
    /// first slice.
    fn before(&self, id: KeyHypothesisId) -> Vec<KeyHypothesisId> {
        let parent = self.layers.key.get(id).parent;
        let mut all: Vec<KeyHypothesisId> = self.layers.merged.pasts_of(id).collect();
        if parent != KeyHypothesisId::NONE && !all.contains(&parent) {
            all.push(parent);
        }
        all
    }

    /// Reports whether a hypothesis goes on with the chord of one before it. For its parent it is stored. For a past only the
    /// hypothesis is stored, and it goes on where the chord is the same, since no chord begins that already sounds.
    fn goes_on(&self, id: KeyHypothesisId, from: KeyHypothesisId) -> bool {
        let hypothesis = self.layers.key.get(id);
        match from == hypothesis.parent {
            true => hypothesis.parent != hypothesis.previous,
            false => self.layers.segment(from).heard.chord == self.layers.segment(id).heard.chord,
        }
    }

    /// Hears the slice of a hypothesis again after one before it, or at the start of the music after none.
    fn way(&self, id: KeyHypothesisId, from: KeyHypothesisId, at: usize, steps: &mut Steps) -> Way {
        let mut segment = self.layers.segment(id);
        let before = if from == KeyHypothesisId::NONE {
            KeysNow::opening(KeyMemory::opening(&segment).play, segment.heard.chord)
        } else {
            let goes_on = self.goes_on(id, from);
            let start = if goes_on { self.layers.segment(from).heard.start as usize } else { at };
            segment.heard.start = start as u32;
            segment.heard.duration = self.slices[at].end() - self.slices[start].start;
            let now = self.keys(from);
            if goes_on { now } else { KeysNow::opening(now.play, segment.heard.chord) }
        };
        let KeySegment { heard: chord, .. } = segment;
        let made_of = (before, chord.start, chord.chord, chord.bass_tpc(), chord.members_heard);
        let hear = || Arc::new(before.hear(&segment, self.slices));
        Way { from, chord: ChordHeld::of(&chord), heard: steps.entry(made_of).or_insert_with(hear).clone() }
    }

    /// Hears the slice of a hypothesis again after each of those that lead to it, and checks that together they give the
    /// keys kept for it.
    fn ways(&self, id: KeyHypothesisId, steps: &mut Steps) -> Result<Vec<Way>, Differs> {
        let at = self.slice_of(id);
        let mut before = self.before(id);
        if before.is_empty() {
            before.push(KeyHypothesisId::NONE);
        }
        let ways: Vec<Way> = before.into_iter().map(|from| self.way(id, from, at, steps)).collect();
        let kept = self.keys(id);
        let by_all = &self.layers.keys_heard[at].by_all;
        let mut locals: Option<Locals> = None;
        for way in &ways {
            let (now, _) = &*way.heard;
            let play = by_all.after(now.play);
            if play.with_locals(kept.play.locals) != kept.play || now.awaited != kept.awaited {
                return Err(Differs { slice: at, hypothesis: id });
            }
            locals = Some(locals.map_or(play.locals, |locals| locals.union(play.locals)));
        }
        match locals == Some(kept.play.locals) {
            true => Ok(ways),
            false => Err(Differs { slice: at, hypothesis: id }),
        }
    }

    /// Returns the latest events by which places came to be held. The places may be of different slices.
    fn latest(&self, places: &[Held]) -> Result<Latest, Differs> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let mut places = places.to_vec();
        places.sort_unstable_by_key(|&(id, _)| id.0);
        for of_slice in places.chunk_by(|a, b| self.slice_of(a.0) == self.slice_of(b.0)) {
            self.find(of_slice, &mut found)?;
        }
        let came = found.of_all(&places);
        Ok(found.told(&came))
    }

    /// Finds how places of one slice came to be held. It follows them back slice by slice, to an event on every way or to
    /// a place already found, and puts the answers together on the way forward.
    fn find(&self, places: &[Held], found: &mut Found) -> Result<(), Differs> {
        let mut followed: Vec<Vec<(Held, Step)>> = Vec::new();
        let mut places = places.to_vec();
        loop {
            places.retain(|held| !found.has(held));
            places.sort_unstable_by_key(|&(id, place)| (id.0, place));
            places.dedup();
            if places.is_empty() {
                break;
            }
            let (mut before, mut steps) = (Vec::new(), Steps::default());
            let mut slice = Vec::with_capacity(places.len());
            for of_one in places.chunk_by(|(a, _), (b, _)| a == b) {
                let id = of_one[0].0;
                let ways = self.ways(id, &mut steps)?;
                for &held in of_one {
                    let step = self.step(held, &ways, found);
                    before.extend(step.asks());
                    slice.push((held, step));
                }
            }
            followed.push(slice);
            places = before;
        }
        for (held, step) in followed.into_iter().rev().flatten() {
            let came = found.after(self.slice_of(held.0), step);
            found.keep(held, came);
        }
        Ok(())
    }

    /// Where a place held after a slice comes from, on every way there.
    fn step(&self, (id, place): Held, ways: &[Way], found: &mut Found) -> Step {
        let at = self.slice_of(id);
        let mut step = Step::default();
        for way in ways {
            let from = match place {
                Place::Established => self.established_by(id, way, at),
                Place::Local(key, stage) => self.local_by(way, at, (key, stage)),
                Place::Cadence => self.cadence_by(way, at),
            };
            from.into_iter().for_each(|from| step.add(from, found));
        }
        step
    }

    fn event(&self, way: &Way, at: usize, (key, held): (Key, Key), by: By) -> KeyEvent {
        KeyEvent { at, key, held, heard: Some(way.chord), by }
    }

    fn established_by(&self, id: KeyHypothesisId, way: &Way, at: usize) -> Vec<From> {
        let kept = self.keys(id).play;
        let (now, heeded) = &*way.heard;
        if kept.opening {
            let key = kept.established;
            return vec![From::By(KeyEvent { at: 0, key, held: key, heard: None, by: By::Start })];
        }
        if let Some(event) = self.established_for_all(way, at) {
            return vec![From::By(event)];
        }
        debug_assert!(!now.play.opening);
        let each = heeded.each.iter().map(|(before, _, changes)| {
            let held = before.established();
            let event = |key, by| self.event(way, at, (key, held), by);
            let establishes = |change: &Change| match *change {
                Change::Settled { key, by } => {
                    let dominant = self.dominant((way.from, way.chord), by.dominant());
                    Some(From::By(event(key, By::Settled { by, dominant, for_all: false })))
                }
                // The cadence is found with those that the hypothesis before held open.
                Change::Confirmed { key, instead_of } => {
                    Some(From::Confirmed(Confirmation { at, key, instead_of }, (way.from, Place::Cadence)))
                }
                _ => None,
            };
            let found = changes.iter().rev().find_map(establishes);
            found.unwrap_or(From::Before((way.from, Place::Established)))
        });
        each.collect()
    }

    /// The event by which every history came to hold the key established after the slice, where this one's own step does
    /// not give it.
    fn established_for_all(&self, way: &Way, at: usize) -> Option<KeyEvent> {
        let HeardByAll { settled, left, .. } = &self.layers.keys_heard[at].by_all;
        let own = way.heard.0.play;
        let given_up = left.iter().rev().find_map(|left| Some((left, left.stated(own.established)?)));
        if let Some((left, stated)) =
            given_up.filter(|_| !own.opening || self.is_settled(at, own.established))
        {
            let by = By::TookOver { why: left.why(), stated };
            return Some(KeyEvent { at, key: left.to(), held: own.established, heard: None, by });
        }
        if !own.opening {
            return None;
        }
        let own = settled.iter().find(|settled| settled.key == own.established)?;
        self.settling(own, settled)
    }

    /// The event by which a sign settled a key for every history, one of those settled up to a slice.
    fn settling(&self, settled: &SettledForAll, all: &[SettledForAll]) -> Option<KeyEvent> {
        let (key, at) = (settled.key, settled.at as usize);
        let (heard, by) = match settled.with {
            SettledWith::Sign { by, after, chord } => {
                let dominant = self.dominant((after, chord), by.dominant());
                (Some(chord), By::Settled { by, dominant, for_all: true })
            }
            SettledWith::OpeningTonic => {
                let by_sign = |other: &&SettledForAll| matches!(other.with, SettledWith::Sign { .. });
                let beside = all.iter().find(by_sign).and_then(|other| self.settling(other, all))?;
                (None, By::SettledAsOpeningTonic { beside: Box::new(beside) })
            }
        };
        Some(KeyEvent { at, key, held: key, heard, by })
    }

    fn is_settled(&self, at: usize, key: Key) -> bool {
        self.layers.keys_heard[at].by_all.settled.iter().any(|settled| settled.key == key)
    }

    fn local_by(&self, way: &Way, at: usize, local: (Key, Tonicized)) -> Vec<From> {
        let heeded = &way.heard.1;
        let brings = |change: &Change| match *change {
            Change::ComesIn { key, by, beside: held, .. } => {
                let dominant = by.dominant().and_then(|lead| self.dominant((way.from, way.chord), lead));
                // A line that rises is read from the notes, whatever the chord.
                let reads_chord = !matches!(by, Signed::Subtonic(RaisedSixth::Rises { .. }));
                let heard = reads_chord.then_some(way.chord);
                Some(KeyEvent { at, key, held, heard, by: By::Sign(by, dominant) })
            }
            _ => None,
        };
        let stood = |place: usize| {
            let (before, _, changes) = &heeded.each[place];
            let came = changes.iter().rev().find_map(&brings);
            let kept =
                || before.local().map(|(key, stage)| From::Before((way.from, Place::Local(key, stage))));
            came.map(From::By).or_else(kept)
        };
        let is_it = |place: &usize| heeded.each[*place].1.local() == Some(local);
        let mut from: Vec<From> = (0..heeded.each.len()).filter(is_it).filter_map(stood).collect();
        let kept_major = heeded.kept_major.iter().filter(|(_, key, stage)| (*key, *stage) == local);
        from.extend(kept_major.filter_map(|&(place, ..)| {
            let (key, stage) = heeded.each[place].0.local()?;
            Some(From::Before((way.from, Place::Local(key, stage))))
        }));
        let back = heeded.brought_back.iter().filter_map(brings);
        let is_back = |event: &KeyEvent| local == (event.key, Tonicized::AtApplied);
        from.extend(back.filter(is_back).map(From::By));
        from
    }

    fn cadence_by(&self, way: &Way, at: usize) -> Vec<From> {
        let each = way.heard.1.each.iter().filter(|(_, after, _)| after.is_cadence_open());
        let from = each.map(|(_, _, changes)| {
            let arrives = |change: &Change| match *change {
                Change::CadenceArrives { key, dominant, beside } => {
                    let by = By::Cadence(self.dominant((way.from, way.chord), dominant));
                    Some(From::By(self.event(way, at, (key, beside), by)))
                }
                _ => None,
            };
            let arrives = changes.iter().rev().find_map(arrives);
            arrives.unwrap_or(From::Before((way.from, Place::Cadence)))
        });
        from.collect()
    }

    /// The dominant that a step read, as the segment before the step's chord has it: the state keeps where it leads to and
    /// its root, which its chord must have.
    fn dominant(&self, (from, chord): (KeyHypothesisId, ChordHeld), lead: Lead) -> Option<ChordHeld> {
        if from == KeyHypothesisId::NONE {
            return None;
        }
        let path = self.layers.key.path_back(from).map(|id| self.layers.segment(id).heard);
        let before = path.into_iter().find(|segment| (segment.start as usize) < chord.start)?;
        let leads = lead_of(before.chord, before.bass_tpc(), before.members_heard)?;
        (leads.root == lead.root && leads.goal == lead.goal).then_some(ChordHeld::of(&before))
    }
}
