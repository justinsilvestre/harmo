//! The readings offered at the slices heard, as they are ranked before the listener goes back from any cadence, and the stretches
//! that lead to the cadences heard, which are found from them (`offers::order::look_back`).

use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::affordable_labels;
use crate::offers::order::look_back::{LookBack, LookBacks, Ranked};
use crate::offers::order::{KeyFits, Moment, SegmentsHeard};
use crate::rules::key::group_boundary::{LOOK_AHEAD, begins_group};
use std::sync::Arc;

/// The stretches in which the moment heard lies that lead to a cadence heard since, or at the moment itself, in the order of the
/// cadences, where they change the order of the keys, `keys` before (`LookBacks::leading`).
pub fn leading(heard: &Heard, keys: &KeyFits, config: &OfferConfig) -> Vec<LookBack> {
    let bass = |at: usize| Some(heard.bass_memory(at)?.held?.tpc);
    let find = || {
        let basses = (0..heard.slices().len()).map(bass).collect();
        let slices = heard.slices();
        let is_judged = |at: usize| heard.is_over() || slices[at].start + LOOK_AHEAD <= heard.end() + 1e-6;
        let groups = (0..slices.len()).map(|at| is_judged(at) && begins_group(slices, at)).collect();
        Arc::new(LookBacks::new(SegmentsHeard::shared(heard), basses, groups))
    };
    let look_backs = heard.shared_pools().look_backs.get_or_build((heard.music(), config.offers()), find);
    let rank = |at: usize| ranked(&heard.when(at, f64::INFINITY), config);
    look_backs.leading((heard.slices(), heard.now()), keys, &rank)
}

fn ranked(heard: &Heard, config: &OfferConfig) -> Option<Arc<Ranked>> {
    heard.shared_pools().ranked.get_or_find(heard, config, || {
        let pool = OfferPool::for_offers_once(heard, config)?;
        let _ordering = crate::engine::unscored::ordering();
        let labels = affordable_labels(heard, &pool, config);
        (!labels.is_empty()).then(|| Arc::new(Ranked::of(&Moment::alone(heard), &labels)))
    })
}
