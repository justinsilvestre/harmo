//! The histories from which the listener states offer a moment's readings: one for each state held at the moment's
//! slice that leads to a state held at the report point, with every way the music went on from it and every way
//! it came to the chord it holds. Histories that leave the same state are one (docs/design/listener-state.md,
//! principle 5), so which of them the search stored as the one held for a state, and which as its pasts, decides
//! nothing: where the chord of the moment began is read from every history that left the state, and what followed
//! the moment from every state that followed it (decision 30). What a reading of the moment needs from what
//! followed it, the span of its chord, the members heard in it and how it came to be named, the keys in play by the
//! report point and the chords that followed (`offer::common_chord`), is read along each future alike.

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::memory::key::play::Tonicized;
use crate::pitch::Tpc;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use std::sync::{Mutex, OnceLock};

/// How a stored hypothesis follows one at the slice before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    /// It extends the segment of the hypothesis before.
    Extends,
    /// It opens a new segment after it.
    Opens,
    /// The hypothesis before is one of its pasts: its history left the same state.
    Merged,
}

/// Where a chord ends on a future of a history, the members of it heard by then (one bit each from the root), how
/// it is named there, and the tonics of the keys in play on that future, up to the chord's end and on any way on
/// from there: the notes bear a chord out or not by where it ends, whatever follows, so a reading is borne out with
/// its key in play on one future where both hold for one of its ends.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChordEnd {
    pub end: usize,
    pub members: u8,
    pub label: Label,
    pub tonics: Tonics,
}

/// The stored hypotheses from the moment's slice on the way to a state held at the report point, each with those
/// that follow it there.
pub struct Futures {
    /// The first hypothesis stored at the moment's slice; those stored from it on are indexed from it.
    first: u32,
    /// The slice of each hypothesis stored from `first` on.
    slices: Vec<u32>,
    /// Where the hypotheses that follow each begin in `next`, and those hypotheses, each with how it follows.
    offsets: Vec<u32>,
    next: Vec<(KeyHypothesisId, Link)>,
    ends: Vec<OnceLock<Vec<ChordEnd>>>,
    keys: Vec<OnceLock<Tonics>>,
    areas: Vec<OnceLock<Keys>>,
    starts: Mutex<FastHashMap<KeyHypothesisId, usize>>,
    turns: Mutex<FastHashMap<(KeyHypothesisId, Key), Keys>>,
}

impl Futures {
    /// Returns the hypotheses stored at the moment's slice from which a way leads to one of `held` by the report
    /// point, in the order they were stored, with the futures of all: the hypotheses stored after the moment on
    /// those ways, each with those that follow it, as its own history's next hypothesis or as the hypothesis its
    /// history was merged into. They are visited latest first, each once: a hypothesis is stored after its parent
    /// and its pasts, so every way to it has been followed by the time it is reached.
    pub fn of(heard: &Heard, held: &[KeyHypothesisId]) -> (Vec<KeyHypothesisId>, Futures) {
        let now = heard.now();
        let first = if now == 0 { 0 } else { heard.first_stored_after(now - 1) };
        let after = heard.first_stored_after(now);
        let end = held.iter().map(|h| h.0 + 1).max().unwrap_or(after).max(after);
        let count = end.saturating_sub(first) as usize;
        let index = |hypothesis: KeyHypothesisId| {
            hypothesis.0.checked_sub(first).map(|at| at as usize).filter(|&at| at < count)
        };
        let mut on_path = vec![false; count];
        for &hypothesis in held {
            if let Some(at) = index(hypothesis) {
                on_path[at] = true;
            }
        }
        let mut edges: Vec<(u32, KeyHypothesisId, Link)> = Vec::new();
        for at in ((after - first) as usize..count).rev() {
            if !on_path[at] {
                continue;
            }
            let point = KeyHypothesisId::new(first + at as u32);
            let parent = heard.parent_of(point);
            let link = if heard.previous_of(point) == parent { Link::Opens } else { Link::Extends };
            let before = (parent != KeyHypothesisId::NONE).then_some((parent, link));
            let pasts = heard.merged().pasts_of(point).map(|past| (past, Link::Merged));
            for (from, link) in before.into_iter().chain(pasts) {
                if let Some(from) = index(from) {
                    on_path[from] = true;
                    edges.push((from as u32, point, link));
                }
            }
        }
        edges.sort_by_key(|&(from, _, _)| from);
        let mut offsets = vec![0u32; count + 1];
        for &(from, _, _) in &edges {
            offsets[from as usize + 1] += 1;
        }
        for at in 0..count {
            offsets[at + 1] += offsets[at];
        }
        let next = edges.into_iter().map(|(_, point, link)| (point, link)).collect();
        let at_moment = (0..(after - first) as usize).filter(|&at| on_path[at]);
        let states = at_moment.map(|at| KeyHypothesisId::new(first + at as u32)).collect();
        let mut slices = Vec::with_capacity(count);
        let mut slice = now;
        for id in first..end.max(first) {
            while heard.first_stored_after(slice) <= id {
                slice += 1;
            }
            slices.push(slice as u32);
        }
        let futures = Futures {
            first,
            slices,
            offsets,
            next,
            ends: (0..count).map(|_| OnceLock::new()).collect(),
            keys: (0..count).map(|_| OnceLock::new()).collect(),
            areas: (0..count).map(|_| OnceLock::new()).collect(),
            starts: Mutex::default(),
            turns: Mutex::default(),
        };
        (states, futures)
    }

    /// The index of a hypothesis stored from the moment's slice on.
    fn index(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        hypothesis.0.checked_sub(self.first).map(|at| at as usize).filter(|&at| at < self.slices.len())
    }

    /// The hypotheses that follow a hypothesis, each with how it follows.
    fn next_of(&self, hypothesis: KeyHypothesisId) -> &[(KeyHypothesisId, Link)] {
        let Some(at) = self.index(hypothesis) else { return &[] };
        &self.next[self.offsets[at] as usize..self.offsets[at + 1] as usize]
    }

    /// The slice at which a hypothesis was stored.
    fn slice_of(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> usize {
        match self.index(hypothesis) {
            Some(at) => self.slices[at] as usize,
            None => heard.slice_of(hypothesis),
        }
    }

    /// Returns, for the chord a hypothesis holds at its own slice, where it ends, the members heard in it by then and
    /// how it is named there, along each future of the hypothesis to the report point: the chord goes on while a
    /// hypothesis that follows extends its segment, or, where the history left a state with the same chord, in that
    /// state, which may name it in another key from where it began (decision 5).
    pub fn chord_ends(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<ChordEnd> {
        match self.index(hypothesis) {
            Some(at) => self.ends[at].get_or_init(|| self.find_chord_ends(heard, hypothesis)).clone(),
            None => self.find_chord_ends(heard, hypothesis),
        }
    }

    fn find_chord_ends(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<ChordEnd> {
        let segment = heard.segment(hypothesis);
        let members = segment.heard.members_heard;
        let (end, label) = (self.slice_of(heard, hypothesis), segment.label());
        let own = ChordEnd { end, members, label, tonics: self.tonics_through(heard, hypothesis) };
        let mut found: Vec<ChordEnd> = Vec::new();
        let mut seen: FastHashSet<ChordEnd> = FastHashSet::default();
        let mut add = |end: ChordEnd| {
            if seen.insert(end) {
                found.push(end);
            }
        };
        for &(next, link) in self.next_of(hypothesis) {
            let goes_on = match link {
                Link::Extends => true,
                Link::Opens => false,
                Link::Merged => heard.segment(next).heard.chord == segment.heard.chord,
            };
            match goes_on {
                true => {
                    let at = self.index(next).expect("a hypothesis that follows is stored after the moment");
                    let ends = self.ends[at].get_or_init(|| self.find_chord_ends(heard, next));
                    for end in ends {
                        let tonics = end.tonics.with(Tonics::in_play(heard, hypothesis));
                        add(ChordEnd { members: end.members | members, tonics, ..*end });
                    }
                }
                false => add(own),
            }
        }
        if found.is_empty() {
            found.push(own);
        }
        found
    }

    /// Returns the earliest slice at which the chord a hypothesis holds at its own slice began, in its own history or
    /// in a history merged into it while the chord sounded: a history merged with the same chord began it where it
    /// began it in that history, and one merged with another chord began it where it was merged. Every history that
    /// came to the state goes on along every way the music went on from it, and the notes bear out a chord over a
    /// span wherever they bear it out over a shorter one within it, so the earliest is the one that tells.
    pub fn earliest_start(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> usize {
        if let Some(&found) = lock(&self.starts).get(&hypothesis) {
            return found;
        }
        let segment = heard.segment(hypothesis);
        let slice = self.slice_of(heard, hypothesis);
        let parent = heard.parent_of(hypothesis);
        let mut found = match parent != KeyHypothesisId::NONE && heard.previous_of(hypothesis) != parent {
            true => self.earliest_start(heard, parent),
            false => (segment.heard.start as usize).min(slice),
        };
        for past in heard.merged().pasts_of(hypothesis) {
            if heard.segment(past).heard.chord == segment.heard.chord {
                found = found.min(self.earliest_start(heard, past));
            }
        }
        lock(&self.starts).insert(hypothesis, found);
        found
    }

    /// The tonics of the keys in play at the hypothesis and in the states that follow it by the report point.
    pub fn tonics_through(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Tonics {
        Tonics::in_play(heard, hypothesis).with(self.tonics_ahead(heard, hypothesis))
    }

    /// The tonics of the keys in play in the states that follow the hypothesis by the report point.
    fn tonics_ahead(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Tonics {
        let find = || {
            let each = self.next_of(hypothesis).iter();
            each.fold(Tonics::default(), |found, &(next, _)| {
                found.with(Tonics::in_play(heard, next)).with(self.tonics_ahead(heard, next))
            })
        };
        match self.index(hypothesis) {
            Some(at) => *self.keys[at].get_or_init(find),
            None => find(),
        }
    }

    /// Returns the keys other than `key` that the futures of a hypothesis turn to by a segment that begins after the
    /// hypothesis's slice and before `until` (a time), where every chord of the segments between is diatonic in both
    /// keys and the future holds the key it turns to as a key area, not only as an applied chord's goal
    /// (`areas_through`; `offer::common_chord`).
    pub fn turns(&self, heard: &Heard, hypothesis: KeyHypothesisId, key: Key, until: f64) -> Vec<Key> {
        self.turns_from(heard, hypothesis, key, until).keys().collect()
    }

    fn turns_from(&self, heard: &Heard, hypothesis: KeyHypothesisId, key: Key, until: f64) -> Keys {
        if let Some(&found) = lock(&self.turns).get(&(hypothesis, key)) {
            return found;
        }
        let mut found = Keys::default();
        if heard.slices()[self.slice_of(heard, hypothesis)].start >= until {
            return found;
        }
        let chord = heard.segment(hypothesis).heard.chord;
        for &(next, link) in self.next_of(hypothesis) {
            let segment = heard.segment(next);
            let begins = match link {
                Link::Extends => false,
                Link::Opens => true,
                Link::Merged => segment.heard.chord != chord,
            };
            if !begins {
                found = found.with(self.turns_from(heard, next, key, until));
                continue;
            }
            if heard.slices()[self.slice_of(heard, next)].start >= until {
                continue;
            }
            match other_key(&segment, key) {
                Some(other) if self.areas_through(heard, next).holds(other) => found = found.with(Keys::of(other)),
                Some(_) => {}
                None => {
                    let between = segment.reading().chord;
                    let ahead = self.turns_from(heard, next, key, until);
                    if is_diatonic(between, key) {
                        found = found.with(ahead.filter(|other| is_diatonic(between, other)));
                    }
                }
            }
        }
        lock(&self.turns).insert((hypothesis, key), found);
        found
    }
}

impl Futures {
    /// The keys that a hypothesis, or a state that follows it by the report point, holds as a key area and not only
    /// as the goal of an applied chord (decision 17): the key established, a local tonic that came in by a sign
    /// other than an applied chord, one in which a cadence is open, or one that an applied chord brought in and that
    /// stays in play as a further chord begins after the chord the applied chord resolves to.
    fn areas_through(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let find = || {
            let chord = heard.segment(hypothesis).heard.chord;
            let resolved = Keys::at_resolution(heard, hypothesis);
            let each = self.next_of(hypothesis).iter();
            each.fold(Keys::areas_of(heard, hypothesis), |found, &(next, link)| {
                let begins = match link {
                    Link::Extends => false,
                    Link::Opens => true,
                    Link::Merged => heard.segment(next).heard.chord != chord,
                };
                let stays = match begins {
                    true => Keys(resolved.0 & Keys::at_resolution(heard, next).0),
                    false => Keys::default(),
                };
                found.with(stays).with(self.areas_through(heard, next))
            })
        };
        match self.index(hypothesis) {
            Some(at) => *self.areas[at].get_or_init(find),
            None => find(),
        }
    }
}

/// A set of keys, one bit for each, by tonic on the line of fifths and mode.
#[derive(Clone, Copy, Default)]
struct Keys(u128);

impl Keys {
    const LOWEST_TONIC: i32 = -32;

    fn of(key: Key) -> Keys {
        let index = (key.tonic - Keys::LOWEST_TONIC) * 2 + i32::from(key.mode == Mode::Minor);
        assert!((0..128).contains(&index), "key {} out of range", key.name());
        Keys(1 << index)
    }

    fn with(self, other: Keys) -> Keys {
        Keys(self.0 | other.0)
    }

    fn holds(self, key: Key) -> bool {
        self.0 & Keys::of(key).0 != 0
    }

    /// The local tonics a hypothesis holds while the chord an applied chord resolves to sounds.
    fn at_resolution(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let Some(keys) = heard.keys_in_play(hypothesis) else { return Keys::default() };
        let locals = keys.play.locals.each().filter(|&(_, stage)| stage == Tonicized::AtResolution);
        locals.filter_map(|(local, _)| local).fold(Keys::default(), |found, key| found.with(Keys::of(key)))
    }

    /// The keys a hypothesis holds as a key area in itself (`Futures::areas_through`).
    fn areas_of(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let Some(keys) = heard.keys_in_play(hypothesis) else { return Keys::default() };
        let play = keys.play;
        let established = (!play.opening).then(|| Keys::of(play.established)).unwrap_or_default();
        let locals = play.locals.each().filter_map(|(local, stage)| {
            let is_area = stage == Tonicized::No || play.cadence_open;
            local.filter(|_| is_area)
        });
        locals.fold(established, |found, key| found.with(Keys::of(key)))
    }

    fn keys(self) -> impl Iterator<Item = Key> {
        let mut mask = self.0;
        std::iter::from_fn(move || {
            let index = (mask != 0).then(|| mask.trailing_zeros() as i32)?;
            mask &= mask - 1;
            let mode = if index % 2 == 1 { Mode::Minor } else { Mode::Major };
            Some(Key::new(index / 2 + Keys::LOWEST_TONIC, mode))
        })
    }

    fn filter(self, keep: impl Fn(Key) -> bool) -> Keys {
        self.keys().filter(|&key| keep(key)).fold(Keys::default(), |set, key| set.with(Keys::of(key)))
    }
}

/// A set of tonics, one bit for each on the line of fifths, or every tonic: those of the keys in play, every tonic
/// where the opening reading is held or no keys in play were worked out.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub struct Tonics(u128);

impl Tonics {
    const EVERY: Tonics = Tonics(u128::MAX);

    fn bit(tonic: Tpc) -> u128 {
        1u128.checked_shl((tonic + 64) as u32).unwrap_or(0)
    }

    /// The tonics of the keys a hypothesis holds in play: every tonic where it holds the opening reading or worked
    /// out no keys in play.
    fn in_play(heard: &Heard, hypothesis: KeyHypothesisId) -> Tonics {
        match heard.keys_in_play(hypothesis) {
            Some(keys) if !keys.play.opening => {
                let locals = keys.play.locals.keys().fold(0, |set, key| set | Tonics::bit(key.tonic));
                Tonics(Tonics::bit(keys.play.established.tonic) | locals)
            }
            _ => Tonics::EVERY,
        }
    }

    fn with(self, other: Tonics) -> Tonics {
        Tonics(self.0 | other.0)
    }

    /// Reports whether a key with the tonic is in play.
    pub fn holds(self, tonic: Tpc) -> bool {
        self.0 == Tonics::EVERY.0 || self.0 & Tonics::bit(tonic) != 0
    }
}

/// Returns the key other than `key` that a segment is in or tonicizes, the key first.
fn other_key(segment: &KeySegment, key: Key) -> Option<Key> {
    let label = segment.label();
    [Some(label.key), label.tonicized].into_iter().flatten().find(|k| *k != key)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
