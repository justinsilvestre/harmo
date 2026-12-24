//! The offering pools of an analysis built most recently, shared by every reader that asks for one of them.
//!
//! A pool depends only on the analysis and the music heard, and the readers of a moment ask for the same few pools
//! (the music heard by the report point at the time, and once settled). Keeping the last few pools built lets each
//! of them be built once for a moment whose readers run together. Keeping every pool of a piece would hold
//! thousands of hypotheses for every slice and every lag at once.

use super::{Futures, OfferPool};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::offered::key_changes::heard::TurnsHeard;
use crate::offers::order::SegmentsHeard;
use crate::offers::told::LikeliestHistories;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// What decides a pool: the slices read (by address), the moment, the last slice heard, whether every past is
/// kept, and the order its hypotheses are put in (`OfferConfig::pool_order`).
type PoolKey = (usize, usize, usize, bool, Option<u64>);

/// How many of the pools built last are kept.
const KEPT: usize = 8;

/// What decides the music heard: the slices read (by address) and the last slice heard.
type Music = (usize, usize);

/// What the moments read at the end of the piece all need and none changes, found once and kept with the music it is of.
pub struct AtTheEnd<T>(Mutex<Option<(Music, Arc<T>)>>);

impl<T> Default for AtTheEnd<T> {
    fn default() -> AtTheEnd<T> {
        AtTheEnd(Mutex::new(None))
    }
}

impl<T> AtTheEnd<T> {
    /// Returns what is kept for the music heard, where that is the whole piece, or builds it with `build` and keeps it.
    /// Before the end it is built for the moment alone.
    pub fn get_or_build(&self, heard: &Heard, build: impl FnOnce() -> T) -> Arc<T> {
        if !heard.is_over() {
            return Arc::new(build());
        }
        let (slices, _, last) = heard.identity();
        let mut kept = self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match kept.as_ref().filter(|(music, _)| *music == (slices, last)) {
            Some((_, found)) => Arc::clone(found),
            None => {
                let found = Arc::new(build());
                *kept = Some(((slices, last), Arc::clone(&found)));
                found
            }
        }
    }
}

/// The pools built last for an analysis, latest last.
#[derive(Default)]
pub struct SharedPools {
    pools: Mutex<VecDeque<(PoolKey, Option<Arc<OfferPool>>)>>,
    /// The futures of the hypotheses (`Futures::of`).
    pub(super) futures: AtTheEnd<Futures>,
    /// The segments of the music, with how likely each key is there (`offers::order::KeyFits`).
    pub segments: AtTheEnd<SegmentsHeard>,
    /// The earliest slice at which the chord each hypothesis holds began in any history that came to it
    /// (`Futures::earliest_start`), found once for the analysis: it depends on nothing heard after the hypothesis,
    /// so not on the moment or the report point of the pool that asks.
    starts: Mutex<FastHashMap<KeyHypothesisId, u32>>,
    /// The latest such slice (`Futures::latest_start`).
    latest: Mutex<FastHashMap<KeyHypothesisId, u32>>,
    /// The likeliest history of each hypothesis, found once for the analysis: it depends on nothing heard after the
    /// hypothesis.
    histories: OnceLock<LikeliestHistories>,
    /// The turns to another key heard at each slice, found once for the analysis: they depend on nothing heard later than two
    /// bars after it.
    turns: OnceLock<TurnsHeard>,
}

impl SharedPools {
    /// Returns the pool kept under `key`, or builds it with `build` and keeps it in place of the one built longest
    /// ago. The lock is not held while a pool is built, so two threads may build the same pool; they build it alike.
    pub(super) fn get_or_build(
        &self,
        key: PoolKey,
        build: impl FnOnce() -> Option<OfferPool>,
    ) -> Option<Arc<OfferPool>> {
        if let Some((_, pool)) = self.lock().iter().find(|(kept, _)| *kept == key) {
            return pool.clone();
        }
        let pool = build().map(Arc::new);
        let mut pools = self.lock();
        if !pools.iter().any(|(kept, _)| *kept == key) {
            if pools.len() == KEPT {
                pools.pop_front();
            }
            pools.push_back((key, pool.clone()));
        }
        pool
    }

    /// The likeliest history of each hypothesis of the analysis that `heard` hears.
    pub fn likeliest_histories(&self, heard: &Heard) -> &LikeliestHistories {
        self.histories.get_or_init(|| LikeliestHistories::of(&heard.to_the_end()))
    }

    /// The turns to another key heard at each slice of the analysis that `heard` hears.
    pub fn turns_heard(&self, heard: &Heard) -> &TurnsHeard {
        self.turns.get_or_init(|| TurnsHeard::of(&heard.to_the_end()))
    }

    /// The earliest start found for a hypothesis, if any.
    pub(super) fn start_of(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        let starts = self.starts.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        starts.get(&hypothesis).map(|&start| start as usize)
    }

    /// Keeps the earliest start found for a hypothesis.
    pub(super) fn keep_start(&self, hypothesis: KeyHypothesisId, start: usize) {
        let mut starts = self.starts.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        starts.insert(hypothesis, start as u32);
    }

    /// The latest start found for a hypothesis, if any.
    pub(super) fn latest_of(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        let starts = self.latest.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        starts.get(&hypothesis).map(|&start| start as usize)
    }

    /// Keeps the latest start found for a hypothesis.
    pub(super) fn keep_latest(&self, hypothesis: KeyHypothesisId, start: usize) {
        let mut starts = self.latest.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        starts.insert(hypothesis, start as u32);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(PoolKey, Option<Arc<OfferPool>>)>> {
        self.pools.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
