//! The histories from which a moment's readings are offered: one for each state held at the moment's
//! slice that leads to a state held at the report point, with every way the music went on from it and every way
//! it came to the chord it holds. Histories that leave the same state are one (docs/design/listener-state.md,
//! principle 5), so which of them the search stored as the one held for a state, and which as its pasts, decides
//! nothing: where the chord of the moment began is read from every history that left the state, and what followed
//! the moment from every state that followed it (decision 31). What a reading of the moment needs from what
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
use std::cell::OnceCell;
use std::sync::{Arc, Mutex, OnceLock};

/// Up to how many ends of a chord are told apart by comparing each with every other, rather than by hashing.
const FEW_ENDS: usize = 16;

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
/// it is named there, and whether the key it is named in is in play on that future, up to the chord's end or on
/// any way on from there: the notes bear a chord out or not by where it ends, whatever follows, so a reading is
/// borne out with its key in play on one future where both hold for one of its ends. Only whether the key of the
/// label is in play is kept, not every tonic in play, so that futures alike in what tells are one end.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChordEnd {
    pub end: usize,
    pub members: u8,
    pub label: Label,
    pub key_in_play: bool,
}

impl Link {
    /// Packs the index of the hypothesis that follows (from the moment's first) with how it follows.
    fn pack(at: usize, link: Link) -> u32 {
        let code = match link {
            Link::Extends => 0,
            Link::Opens => 1,
            Link::Merged => 2,
        };
        u32::try_from(at << 2).expect("fewer hypotheses ahead than 2^30") | code
    }

    fn unpack(packed: u32) -> (usize, Link) {
        let link = match packed & 3 {
            0 => Link::Extends,
            1 => Link::Opens,
            _ => Link::Merged,
        };
        ((packed >> 2) as usize, link)
    }
}

/// A `ChordEnd` as kept for each hypothesis: the label as its index in `Labels`, with the tonic of its key.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct End {
    end: u32,
    label: u32,
    tonic: i16,
    members: u8,
    key_in_play: bool,
}

/// The labels the ends of chords name, each once.
#[derive(Default)]
struct Labels {
    named: Vec<Label>,
    index: FastHashMap<Label, u32>,
}

impl Labels {
    fn index_of(&mut self, label: Label) -> u32 {
        let Labels { named, index } = self;
        *index.entry(label).or_insert_with(|| {
            named.push(label);
            (named.len() - 1) as u32
        })
    }
}

/// The stored hypotheses from the moment's slice on the way to a state held at the report point, each with those
/// that follow it there.
pub struct Futures {
    /// The first hypothesis stored at the moment's slice; those stored from it on are indexed from it.
    first: u32,
    /// The slice of each hypothesis stored from `first` on.
    slices: Vec<u32>,
    /// Where the hypotheses that follow each begin in `next`, and those hypotheses, each with how it follows
    /// (`Link::pack`).
    offsets: Vec<u32>,
    next: Vec<u32>,
    /// The ends of the chord of each hypothesis (`chord_ends`), once found, with the labels they name.
    ends: Vec<OnceLock<Arc<[End]>>>,
    labels: Mutex<Labels>,
    keys: Vec<OnceLock<Tonics>>,
    areas: Vec<OnceLock<Keys>>,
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
        let mut edges: Vec<(u32, u32)> = Vec::new();
        let mut offsets = vec![0u32; count + 1];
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
                    offsets[from + 1] += 1;
                    edges.push((from as u32, Link::pack(at, link)));
                }
            }
        }
        for at in 0..count {
            offsets[at + 1] += offsets[at];
        }
        let mut next = vec![0u32; edges.len()];
        let mut filled = offsets.clone();
        for (from, packed) in edges {
            next[filled[from as usize] as usize] = packed;
            filled[from as usize] += 1;
        }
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
            labels: Mutex::default(),
            keys: (0..count).map(|_| OnceLock::new()).collect(),
            areas: (0..count).map(|_| OnceLock::new()).collect(),
            turns: Mutex::default(),
        };
        (states, futures)
    }

    /// The index of a hypothesis stored from the moment's slice on.
    fn index(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        hypothesis.0.checked_sub(self.first).map(|at| at as usize).filter(|&at| at < self.slices.len())
    }

    /// The hypotheses that follow a hypothesis, each with how it follows.
    fn next_of(&self, hypothesis: KeyHypothesisId) -> impl Iterator<Item = (KeyHypothesisId, Link)> + '_ {
        let each = match self.index(hypothesis) {
            Some(at) => &self.next[self.offsets[at] as usize..self.offsets[at + 1] as usize],
            None => &[],
        };
        each.iter().map(|&packed| {
            let (at, link) = Link::unpack(packed);
            (KeyHypothesisId::new(self.first + at as u32), link)
        })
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
        let found;
        let ends = match self.index(hypothesis) {
            Some(at) => self.ends[at].get_or_init(|| self.find_chord_ends(heard, hypothesis)),
            None => {
                found = self.find_chord_ends(heard, hypothesis);
                &found
            }
        };
        let labels = lock(&self.labels);
        let named = |end: &End| ChordEnd {
            end: end.end as usize,
            members: end.members,
            label: labels.named[end.label as usize],
            key_in_play: end.key_in_play,
        };
        ends.iter().map(named).collect()
    }

    fn find_chord_ends(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Arc<[End]> {
        let segment = heard.segment(hypothesis);
        let members = segment.heard.members_heard;
        let goes_on = |next: KeyHypothesisId, link: Link| match link {
            Link::Extends => true,
            Link::Opens => false,
            Link::Merged => heard.segment(next).heard.chord == segment.heard.chord,
        };
        let ends_of = |next: KeyHypothesisId| {
            let at = self.index(next).expect("a hypothesis that follows is stored after the moment");
            self.ends[at].get_or_init(|| self.find_chord_ends(heard, next))
        };
        let in_play = OnceCell::new();
        let in_play = || *in_play.get_or_init(|| Tonics::in_play(heard, hypothesis));
        let adds = |end: &End| {
            end.members | members != end.members
                || (!end.key_in_play && in_play().holds(Tpc::from(end.tonic)))
        };
        // Where the chord goes on along every way and the ways share their ends (as hypotheses on one run of a chord
        // do), and going on from this hypothesis adds no member and no key in play to any of them, they are this
        // hypothesis's ends as they are, and are kept once for all.
        let mut shared: Option<&Arc<[End]>> = None;
        let is_shared = self.next_of(hypothesis).all(|(next, link)| {
            goes_on(next, link) && {
                let ends = ends_of(next);
                *shared.get_or_insert(ends) == ends
            }
        });
        if let Some(ends) = shared.filter(|_| is_shared)
            && !ends.iter().any(adds)
        {
            return Arc::clone(ends);
        }
        let own = || {
            let (end, label) = (self.slice_of(heard, hypothesis), segment.label());
            let key_in_play = self.tonics_through(heard, hypothesis).holds(label.key.tonic);
            let tonic = i16::try_from(label.key.tonic).expect("a tonic near the line of fifths' middle");
            let (end, label) = (end as u32, lock(&self.labels).index_of(label));
            End { end, label, tonic, members, key_in_play }
        };
        let mut found: Vec<End> = Vec::new();
        let mut seen: FastHashSet<End> = FastHashSet::default();
        let mut add = |end: End| {
            let is_new = match found.len() < FEW_ENDS {
                true => !found.contains(&end),
                false => {
                    if seen.is_empty() {
                        seen.extend(found.iter().copied());
                    }
                    seen.insert(end)
                }
            };
            if is_new {
                found.push(end);
            }
        };
        let mut read: Vec<&Arc<[End]>> = Vec::new();
        for (next, link) in self.next_of(hypothesis) {
            match goes_on(next, link) {
                true => {
                    let ends = ends_of(next);
                    // Ends read already from another way add nothing again.
                    if read.iter().any(|&other| Arc::ptr_eq(other, ends)) {
                        continue;
                    }
                    read.push(ends);
                    for end in ends.iter() {
                        let key_in_play = end.key_in_play || in_play().holds(Tpc::from(end.tonic));
                        add(End { members: end.members | members, key_in_play, ..*end });
                    }
                }
                false => add(own()),
            }
        }
        if found.is_empty() {
            found.push(own());
        }
        found.into()
    }

    /// Returns the earliest slice at which the chord a hypothesis holds at its own slice began, in its own history or
    /// in a history merged into it while the chord sounded: a history merged with the same chord began it where it
    /// began it in that history, and one merged with another chord began it where it was merged. Every history that
    /// came to the state goes on along every way the music went on from it, and the notes bear out a chord over a
    /// span wherever they bear it out over a shorter one within it, so the earliest is the one that tells.
    pub fn earliest_start(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> usize {
        if let Some(found) = heard.shared_pools().start_of(hypothesis) {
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
        heard.shared_pools().keep_start(hypothesis, found);
        found
    }

    /// Returns the latest slice at which a history that came to a hypothesis's state began the chord it holds, as
    /// `earliest_start` finds the earliest: a chord is kept from a moment by a note under it (`stray_note`) only where every
    /// one of those histories hears the note under it.
    pub fn latest_start(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> usize {
        if let Some(found) = heard.shared_pools().latest_of(hypothesis) {
            return found;
        }
        let segment = heard.segment(hypothesis);
        let slice = self.slice_of(heard, hypothesis);
        let parent = heard.parent_of(hypothesis);
        let mut found = match parent != KeyHypothesisId::NONE && heard.previous_of(hypothesis) != parent {
            true => self.latest_start(heard, parent),
            false => (segment.heard.start as usize).min(slice),
        };
        for past in heard.merged().pasts_of(hypothesis) {
            if heard.segment(past).heard.chord == segment.heard.chord {
                found = found.max(self.latest_start(heard, past));
            }
        }
        heard.shared_pools().keep_latest(hypothesis, found);
        found
    }

    /// The tonics of the keys in play at the hypothesis and in the states that follow it by the report point. Each
    /// hypothesis's are kept, so that the keys in play of each state are worked out once.
    pub fn tonics_through(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Tonics {
        let find = || {
            let own = Tonics::in_play(heard, hypothesis);
            self.next_of(hypothesis)
                .fold(own, |found, (next, _)| found.with(self.tonics_through(heard, next)))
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
        for (next, link) in self.next_of(hypothesis) {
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
                Some(other) if self.areas_through(heard, next).holds(other) => {
                    found = found.with(Keys::of(other))
                }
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
    /// other than an applied chord, or one in which a cadence is open.
    fn areas_through(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let find = || {
            let each = self.next_of(hypothesis);
            let own = Keys::areas_of(heard, hypothesis);
            each.fold(own, |found, (next, _)| found.with(self.areas_through(heard, next)))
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

    /// The keys a hypothesis holds as a key area in itself (`Futures::areas_through`).
    fn areas_of(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let Some(keys) = heard.keys_in_play(hypothesis) else { return Keys::default() };
        let play = keys.play;
        let established = if play.opening { Keys::default() } else { Keys::of(play.established) };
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

    /// Reports whether a key with the tonic is in play. A set joined from several holds a tonic where one of them
    /// does, since only `EVERY` holds every bit: no keys in play span 128 tonics.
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
