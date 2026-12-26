//! The offering pools of an analysis built most recently, shared by every reader that asks for one of them.
//!
//! A pool depends only on the analysis and the music heard, and the readers of a moment ask for the same few pools
//! (the music heard by the report point at the time, and once settled). Keeping the last few pools read lets each
//! of them be built once for a moment whose readers run together. Keeping every pool of a piece would hold
//! thousands of hypotheses for every slice and every lag at once.

use super::futures::Links;
use super::{Futures, OfferPool};
use crate::heard::Heard;
use crate::offers::keys_since_opening::KeysSinceOpening;
use crate::offers::order::SegmentsHeard;
use crate::offers::told::LikeliestHistories;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// What decides a pool: the slices read (by address), the moment, the last slice heard, whether every past is
/// kept, and the order its hypotheses are put in (`OfferConfig::pool_order`).
type PoolKey = (usize, usize, usize, bool, Option<u64>);

/// How many of the pools read last are kept.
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

/// The pools read last for an analysis, latest last.
#[derive(Default)]
pub struct SharedPools {
    pools: Mutex<VecDeque<(PoolKey, Option<Arc<OfferPool>>)>>,
    /// The futures of the hypotheses (`Futures::of`).
    pub(super) futures: AtTheEnd<Futures>,
    /// The segments of the music, with how likely each key is there (`offers::order::KeyFits`).
    pub segments: AtTheEnd<SegmentsHeard>,
    /// The links between the hypotheses, found once for the analysis.
    links: OnceLock<Arc<Links>>,
    /// The likeliest history of each hypothesis, found once for the analysis: it depends on nothing heard after the
    /// hypothesis.
    histories: OnceLock<LikeliestHistories>,
    /// The keys held since the opening at each slice of the analysis.
    since_opening: OnceLock<KeysSinceOpening>,
}

impl SharedPools {
    /// Returns the pool kept under `key`, or builds it with `build` and keeps it in place of the one read longest
    /// ago. The lock is not held while a pool is built, so two threads may build the same pool; they build it alike.
    pub(super) fn get_or_build(
        &self,
        key: PoolKey,
        build: impl FnOnce() -> Option<OfferPool>,
    ) -> Option<Arc<OfferPool>> {
        {
            // One read again is kept as if just built: the moments of a bar all read that of its strong beat.
            let mut pools = self.lock();
            if let Some(found) =
                pools.iter().position(|(kept, _)| *kept == key).and_then(|at| pools.remove(at))
            {
                let pool = found.1.clone();
                pools.push_back(found);
                return pool;
            }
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

    /// The keys held since the opening at each slice of the analysis that `heard` hears.
    pub fn keys_since_opening(&self, heard: &Heard) -> &KeysSinceOpening {
        self.since_opening.get_or_init(|| KeysSinceOpening::of(&heard.to_the_end()))
    }

    /// The links between the hypotheses of the analysis that `heard` hears.
    pub(super) fn links(&self, heard: &Heard) -> Arc<Links> {
        Arc::clone(self.links.get_or_init(|| Arc::new(Links::of(&heard.to_the_end()))))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(PoolKey, Option<Arc<OfferPool>>)>> {
        self.pools.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
