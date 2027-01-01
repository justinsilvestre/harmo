//! The offering pools of an analysis built most recently, shared by every reader that asks for one of them.
//!
//! A pool depends only on the analysis and the music heard, and the readers of a moment ask for the same few pools
//! (the music heard by the report point at the time, and once settled). Keeping the last few pools read lets each
//! of them be built once for a moment whose readers run together. Keeping every pool of a piece would hold
//! thousands of hypotheses for every slice and every lag at once.

use super::futures::Links;
use super::reach::Reach;
use super::{Futures, OfferPool, ToldForGood};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::{OffersBy, ReadingsBy};
use crate::offers::keys_since_opening::KeysSinceOpening;
use crate::offers::offered::from_home::HomesHeard;
use crate::offers::offered::holders::{Listing, ToList};
use crate::offers::order::look_back::{LookBacks, Ranked};
use crate::offers::order::roots_held::RootsHeld;
use crate::offers::order::{Closes, Moment, SegmentsHeard};
use crate::offers::told::{ChordOpenings, LikeliestHistories, Opened};
use std::collections::VecDeque;
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock};

/// What decides a pool: the slices read (by address), the moment, the last slice heard, whether every past is
/// kept, and the order its hypotheses are put in (`OfferConfig::pool_order`).
type PoolKey = (usize, usize, usize, bool, Option<u64>);

/// How many of those read last are kept, unless said otherwise.
const KEPT: usize = 8;

/// What decides the music heard: the slices read (by address) and the last slice heard.
pub type Music = (usize, usize);

/// What decides what is read of a moment: the slices read (by address), the moment and the last slice heard (`Heard::identity`).
pub type At = (usize, usize, usize);

/// How many pieces of music heard last the futures are kept for on the way through the piece: that heard at the time and that heard once
/// settled, which the readers of a moment ask about in turn.
const ON_THE_WAY: usize = 2;

/// The futures of the hypotheses for the music heard last, each from an early slice on: what follows a hypothesis by the report point is
/// the same at every moment, so one serves every later moment too (`Futures::of`). Those for the end of the piece are kept apart, since a
/// moment read there also asks how others were first heard (`offered::kept_key`).
#[derive(Default)]
pub struct FuturesHeard {
    /// Latest last.
    on_the_way: Mutex<VecDeque<FuturesFrom>>,
    at_the_end: Mutex<VecDeque<FuturesFrom>>,
}

/// The music heard, the slice its futures begin at, and the futures.
type FuturesFrom = (Music, usize, Arc<Futures>);

impl FuturesHeard {
    /// Returns the futures kept for the music heard, where they begin by the moment's slice, or builds them with `build` from a slice
    /// on and keeps them: from the first slice at the end of the piece, where every moment is read, and otherwise from the moment's.
    pub fn get_or_build(&self, heard: &Heard, build: impl FnOnce(usize) -> Futures) -> Arc<Futures> {
        let (slices, now, last) = heard.identity();
        let (kept, count) = match heard.is_over() {
            true => (&self.at_the_end, 1),
            false => (&self.on_the_way, ON_THE_WAY),
        };
        let mut kept = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let of_music = kept.iter().position(|(music, _, _)| *music == (slices, last));
        let read = of_music.and_then(|at| kept.remove(at)).filter(|(_, from, _)| *from <= now);
        let read = read.unwrap_or_else(|| {
            let from = if heard.is_over() { 0 } else { now };
            ((slices, last), from, Arc::new(build(from)))
        });
        let found = Arc::clone(&read.2);
        while kept.len() >= count {
            kept.pop_front();
        }
        kept.push_back(read);
        found
    }
}

/// What was read last, each under what decides it, latest last.
pub struct ReadLast<K, T, const N: usize = KEPT>(Mutex<VecDeque<(K, T)>>);

impl<K, T, const N: usize> Default for ReadLast<K, T, N> {
    fn default() -> ReadLast<K, T, N> {
        ReadLast(Mutex::default())
    }
}

impl<K: PartialEq, T: Clone, const N: usize> ReadLast<K, T, N> {
    /// Returns what is kept under `key`, or builds it with `build` and keeps it in place of what was read longest ago. The lock
    /// is not held while it is built, so two threads may build the same; they build it alike.
    pub fn get_or_build(&self, key: K, build: impl FnOnce() -> T) -> T {
        if let Some(found) = self.read_again(&key) {
            return found;
        }
        let built = build();
        self.keep(key, built.clone());
        built
    }

    /// Keeps what was built under `key` in place of what was read longest ago.
    pub fn keep(&self, key: K, built: T) {
        let mut kept = self.lock();
        kept.retain(|(other, _)| *other != key);
        while kept.len() >= N {
            kept.pop_front();
        }
        kept.push_back((key, built));
    }

    /// Returns what is kept under `key`, if anything is.
    pub fn get(&self, key: &K) -> Option<T> {
        self.lock().iter().find(|(other, _)| other == key).map(|(_, found)| found.clone())
    }

    /// Returns what is kept under `key`, and keeps it as if just built: the moments of a bar all read the pool of its strong beat.
    /// The lock is held throughout, so that no other thread fills its place meanwhile and more than `N` are kept.
    pub fn read_again(&self, key: &K) -> Option<T> {
        let mut kept = self.lock();
        let at = kept.iter().position(|(other, _)| other == key)?;
        let read = kept.remove(at)?;
        let found = read.1.clone();
        kept.push_back(read);
        Some(found)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(K, T)>> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What was found of each moment of an analysis asked about, with the settings that decide it, kept for good: for what is small.
pub struct FoundOnce<By, T>(Mutex<FastHashMap<(At, By), T>>);

impl<By, T> Default for FoundOnce<By, T> {
    fn default() -> FoundOnce<By, T> {
        FoundOnce(Mutex::default())
    }
}

impl<By: Eq + Hash, T: Clone> FoundOnce<By, T> {
    /// Returns what was found of the moment heard with these settings, if it was asked about.
    pub fn get(&self, heard: &Heard, by: By) -> Option<T> {
        self.lock().get(&(heard.identity(), by)).cloned()
    }

    /// Returns what was found of the moment, or finds it with `find` and keeps it. The lock is not held meanwhile, since finding
    /// it may ask about other moments.
    pub fn get_or_find(&self, heard: &Heard, by: By, find: impl FnOnce() -> T) -> T {
        let key = (heard.identity(), by);
        if let Some(found) = self.lock().get(&key) {
            return found.clone();
        }
        let found = find();
        self.lock().insert(key, found.clone());
        found
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FastHashMap<(At, By), T>> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What the readers of an analysis share.
#[derive(Default)]
pub struct SharedPools {
    pub(super) pools: ReadLast<PoolKey, Option<Arc<OfferPool>>>,
    /// What the notes tell for good of the readings of each moment, as last judged, by the slices read (by address) and the moment.
    pub(super) told_for_good: ReadLast<(usize, usize), Arc<ToldForGood>, 128>,
    /// How much music must have been heard for that.
    reach: OnceLock<Reach>,
    /// The closes heard up to a moment, by the slices read (by address) and the moment.
    pub closes: ReadLast<(usize, usize), Arc<Closes>, 128>,
    /// What the readings of a moment are compared on, by `Heard::identity`.
    pub moments: ReadLast<At, Arc<Moment>, 32>,
    /// The same once the listener has gone back from the cadences heard (`Moment::of`).
    pub moments_looked_back: ReadLast<(At, OffersBy), Arc<Moment>>,
    /// The readings offered at each moment asked about, in order (`offers::offered::holders::listing`); none where no state is
    /// held.
    pub listings: FoundOnce<OffersBy, Option<Arc<Listing>>>,
    /// Those before any chord is named from a home key that goes on beneath (`offers::offered::from_home`).
    pub listings_before_home: FoundOnce<OffersBy, Option<Arc<Listing>>>,
    /// The stretches heard so far within a home key that came back.
    pub homes: ReadLast<(Music, ReadingsBy), Arc<HomesHeard>>,
    /// The readings to be listed at a moment, before any chord is named from home and
    /// before they are put in order: for the reader that ranks them another way while they are
    /// (`offers::offered::holders::ranked_first_unkept`).
    pub unordered: ReadLast<(At, ReadingsBy), Arc<[ToList]>>,
    /// The readings offered at each moment asked about, as they are ranked before the listener goes back from any arrival
    /// (`offers::offered::before_look_back`), if any are offered.
    pub ranked: FoundOnce<ReadingsBy, Option<Arc<Ranked>>>,
    /// The stretches that lead to the cadences heard (`offers::offered::before_look_back`).
    pub look_backs: ReadLast<(Music, ReadingsBy), Arc<LookBacks>>,
    /// The futures of the hypotheses (`Futures::of`).
    pub(super) futures: FuturesHeard,
    /// The segments of the music, with how likely each key is there (`offers::order::KeyFits`).
    pub segments: ReadLast<Music, Arc<SegmentsHeard>>,
    /// The links between the hypotheses, found once for the analysis.
    links: OnceLock<Arc<Links>>,
    /// The likeliest history of each hypothesis, found once for the analysis: it depends on nothing heard after the
    /// hypothesis.
    histories: OnceLock<LikeliestHistories>,
    chord_openings: ChordOpenings,
    /// The keys held since the opening at each slice of the analysis.
    since_opening: OnceLock<KeysSinceOpening>,
    /// The roots that the chords offered at each slice of the analysis may have.
    roots_held: OnceLock<Arc<[RootsHeld]>>,
}

impl SharedPools {
    /// The likeliest history of each hypothesis of the analysis that `heard` hears.
    pub fn likeliest_histories(&self, heard: &Heard) -> &LikeliestHistories {
        self.histories.get_or_init(|| LikeliestHistories::of(&heard.to_the_end()))
    }

    /// Where the chord that `givers` hold is begun, in every history that left their states (`offers::told`).
    pub fn chord_openings(&self, heard: &Heard, givers: &[KeyHypothesisId]) -> Vec<Opened> {
        self.chord_openings.of(heard, givers)
    }

    /// The keys held since the opening at each slice of the analysis that `heard` hears.
    pub fn keys_since_opening(&self, heard: &Heard) -> &KeysSinceOpening {
        self.since_opening.get_or_init(|| KeysSinceOpening::of(&heard.to_the_end()))
    }

    /// The roots that the chords offered at each slice of the analysis that `heard` hears may have.
    pub fn roots_held(&self, heard: &Heard) -> Arc<[RootsHeld]> {
        Arc::clone(self.roots_held.get_or_init(|| RootsHeld::at_each_slice(heard).into()))
    }

    /// How much music must be heard to tell how the notes at each slice of the analysis that `heard` hears go on.
    pub(super) fn reach(&self, heard: &Heard) -> &Reach {
        self.reach.get_or_init(|| Reach::of(heard.to_the_end().slices()))
    }

    /// The links between the hypotheses of the analysis that `heard` hears.
    pub(super) fn links(&self, heard: &Heard) -> Arc<Links> {
        Arc::clone(self.links.get_or_init(|| Arc::new(Links::of(&heard.to_the_end()))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_read_longest_ago_gives_way() {
        let kept: ReadLast<u32, u32, 2> = ReadLast::default();
        for key in [1, 2, 1, 3] {
            kept.get_or_build(key, || key);
        }
        assert_eq!([1, 2, 3].map(|key| kept.get(&key)), [Some(1), None, Some(3)]);
    }

    #[test]
    fn no_more_are_kept_than_asked_for_however_many_threads_read() {
        let kept: ReadLast<u32, u32, 4> = ReadLast::default();
        std::thread::scope(|scope| {
            for thread in 0..8 {
                let kept = &kept;
                scope.spawn(move || {
                    for i in 0..20_000 {
                        kept.get_or_build((i * 7 + thread) % 6, || i);
                    }
                });
            }
        });
        assert!(kept.lock().len() <= 4, "{} kept", kept.lock().len());
    }
}
