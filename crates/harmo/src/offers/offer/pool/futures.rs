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

/// The keys that each hypothesis turns to by one time, as found so far (`Futures::turns`).
pub type Turns = Mutex<FastHashMap<(KeyHypothesisId, Key), Keys>>;

/// Up to how many ends of a chord are told apart by comparing each with every other, rather than by hashing.
const FEW_ENDS: usize = 16;

/// How a stored hypothesis follows one at the slice before.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Link {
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

/// The stored hypotheses on the way to a state held at the report point, from a moment's slice or, once the piece is over,
/// from its first slice, each with those that follow it there. What follows a hypothesis by the report point is the same at
/// every moment, so the moments that are read at the end of the piece share one (`SharedPools::futures`).
pub struct Futures {
    /// The first hypothesis stored at the first slice; those stored from it on are indexed from it.
    first: u32,
    /// Whether each hypothesis stored from `first` on is on the way to a state held at the report point.
    on_path: Vec<bool>,
    /// The slice of each hypothesis stored from `first` on.
    slices: Vec<u32>,
    /// Where the hypotheses that follow each begin in `next`, and those hypotheses, each with how it follows
    /// (`Link::pack`).
    offsets: Vec<u32>,
    next: Vec<u32>,
    /// The ends of the chord of each hypothesis (`chord_ends`), once found, with the labels they name.
    ends: Vec<OnceLock<Arc<[End]>>>,
    labels: Mutex<Labels>,
    /// The tonics of the keys in play at each hypothesis and in the states that follow it (`tonics_through`), and the
    /// keys that it or one of them holds as a key area (`areas_through`).
    tonics: Vec<Tonics>,
    areas: Vec<Keys>,
}

impl Futures {
    /// Returns the futures of the hypotheses stored from the slice `from` on from which a way leads to one of `held` by
    /// the report point: the hypotheses on those ways, each with those that follow it, as its own history's next
    /// hypothesis or as the hypothesis its history was merged into. They are visited latest first, each once: a
    /// hypothesis is stored after its parent and its pasts, so every way to it has been followed by the time it is reached,
    /// and what is found along its futures is passed on to those it follows.
    pub fn of(heard: &Heard, from: usize, held: &[KeyHypothesisId]) -> Futures {
        let first = first_stored_at(heard, from);
        let end = held.iter().map(|h| h.0 + 1).max().unwrap_or(first).max(first);
        let count = (end - first) as usize;
        let index = |hypothesis: KeyHypothesisId| {
            hypothesis.0.checked_sub(first).map(|at| at as usize).filter(|&at| at < count)
        };
        let mut on_path = vec![false; count];
        for &hypothesis in held {
            if let Some(at) = index(hypothesis) {
                on_path[at] = true;
            }
        }
        let mut tonics = vec![Tonics::default(); count];
        let mut areas = vec![Keys::default(); count];
        let mut offsets = vec![0u32; count + 1];
        for at in (0..count).rev() {
            if !on_path[at] {
                continue;
            }
            let point = KeyHypothesisId::new(first + at as u32);
            tonics[at] = tonics[at].with(Tonics::in_play(heard, point));
            areas[at] = areas[at].with(Keys::areas_of(heard, point));
            for from in before(heard, point).filter_map(|(from, _)| index(from)) {
                on_path[from] = true;
                tonics[from] = tonics[from].with(tonics[at]);
                areas[from] = areas[from].with(areas[at]);
                offsets[from + 1] += 1;
            }
        }
        for at in 0..count {
            offsets[at + 1] += offsets[at];
        }
        // The links are read a second time to write them in place: there are far more of them than hypotheses, and a list of
        // them beside `next` would take up more memory than all the rest.
        let mut next = vec![0u32; offsets[count] as usize];
        let mut filled = offsets.clone();
        for at in (0..count).rev().filter(|&at| on_path[at]) {
            for (from, link) in before(heard, KeyHypothesisId::new(first + at as u32)) {
                if let Some(from) = index(from) {
                    next[filled[from] as usize] = Link::pack(at, link);
                    filled[from] += 1;
                }
            }
        }
        let mut slices = Vec::with_capacity(count);
        let mut slice = from;
        for id in first..end {
            while heard.first_stored_after(slice) <= id {
                slice += 1;
            }
            slices.push(slice as u32);
        }
        let ends = (0..count).map(|_| OnceLock::new()).collect();
        Futures { first, on_path, slices, offsets, next, ends, labels: Mutex::default(), tonics, areas }
    }

    /// Returns the hypotheses stored at the moment's slice from which a way leads to a state held at the report point,
    /// in the order they were stored.
    pub fn states_at(&self, heard: &Heard) -> Vec<KeyHypothesisId> {
        let stored = first_stored_at(heard, heard.now())..heard.first_stored_after(heard.now());
        let states = stored.map(KeyHypothesisId::new);
        states.filter(|&state| self.index(state).is_some_and(|at| self.on_path[at])).collect()
    }

    /// The index of a hypothesis stored from the first slice on.
    fn index(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        hypothesis.0.checked_sub(self.first).map(|at| at as usize).filter(|&at| at < self.slices.len())
    }

    /// The index of a hypothesis on the way to a state held at the report point.
    fn index_on_path(&self, hypothesis: KeyHypothesisId) -> usize {
        let at = self.index(hypothesis).filter(|&at| self.on_path[at]);
        at.expect("a hypothesis on the way to a state held at the report point")
    }

    /// The hypotheses that follow a hypothesis, each with how it follows.
    pub fn next_of(&self, hypothesis: KeyHypothesisId) -> impl Iterator<Item = (KeyHypothesisId, Link)> + '_ {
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

    /// Returns the last slice up to which the chord that a hypothesis holds at its own slice goes on, on any of its futures
    /// (`chord_ends`), to the report point at most.
    pub fn chord_end(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Option<usize> {
        self.chord_ends(heard, hypothesis).iter().map(|end| end.end.max(heard.now())).max()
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
            let key_in_play = self.tonics_through(hypothesis).holds(label.key.tonic);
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

    /// The tonics of the keys in play at a hypothesis on the way to a state held at the report point, and in the states
    /// that follow it by then.
    pub fn tonics_through(&self, hypothesis: KeyHypothesisId) -> Tonics {
        self.tonics[self.index_on_path(hypothesis)]
    }

    /// Returns the keys other than `key` that the futures of a hypothesis turn to by a segment that begins after the
    /// hypothesis's slice and before `until` (a time), where every chord of the segments between is diatonic in both
    /// keys and the future holds the key it turns to as a key area, not only as an applied chord's goal
    /// (`areas_through`; `offer::common_chord`). What is found is kept in `kept`, which must hold only what was found
    /// with the same `until`.
    pub fn turns(
        &self,
        heard: &Heard,
        (hypothesis, key): (KeyHypothesisId, Key),
        until: f64,
        kept: &Turns,
    ) -> Vec<Key> {
        self.turns_from(heard, (hypothesis, key), until, kept).keys().collect()
    }

    fn turns_from(
        &self,
        heard: &Heard,
        (hypothesis, key): (KeyHypothesisId, Key),
        until: f64,
        kept: &Turns,
    ) -> Keys {
        if let Some(&found) = lock(kept).get(&(hypothesis, key)) {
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
                found = found.with(self.turns_from(heard, (next, key), until, kept));
                continue;
            }
            if heard.slices()[self.slice_of(heard, next)].start >= until {
                continue;
            }
            match other_key(&segment, key) {
                Some(other) if self.areas_through(next).holds(other) => found = found.with(Keys::of(other)),
                Some(_) => {}
                None => {
                    let between = segment.reading().chord;
                    let ahead = self.turns_from(heard, (next, key), until, kept);
                    if is_diatonic(between, key) {
                        found = found.with(ahead.filter(|other| is_diatonic(between, other)));
                    }
                }
            }
        }
        lock(kept).insert((hypothesis, key), found);
        found
    }

    /// The keys that a hypothesis on the way to a state held at the report point, or a state that follows it by then,
    /// holds as a key area and not only as the goal of an applied chord (decision 17): the key established, a local
    /// tonic that came in by a sign other than an applied chord, or one in which a cadence is open.
    fn areas_through(&self, hypothesis: KeyHypothesisId) -> Keys {
        self.areas[self.index_on_path(hypothesis)]
    }
}

/// The hypotheses at the slice before that a hypothesis follows, each with how it follows: its parent, then its pasts.
fn before(heard: &Heard, hypothesis: KeyHypothesisId) -> impl Iterator<Item = (KeyHypothesisId, Link)> {
    let parent = heard.parent_of(hypothesis);
    let link = if heard.previous_of(hypothesis) == parent { Link::Opens } else { Link::Extends };
    let own = (parent != KeyHypothesisId::NONE).then_some((parent, link));
    own.into_iter().chain(heard.merged().pasts_of(hypothesis).map(|past| (past, Link::Merged)))
}

/// The first hypothesis stored at a slice.
fn first_stored_at(heard: &Heard, slice: usize) -> u32 {
    slice.checked_sub(1).map_or(0, |before| heard.first_stored_after(before))
}

/// A set of keys, one bit for each, by tonic on the line of fifths and mode.
#[derive(Clone, Copy, Default)]
pub struct Keys(u128);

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
