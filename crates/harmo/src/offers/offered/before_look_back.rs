//! The readings offered at the slices heard, as they are ranked before the listener goes back from any cadence, and the stretches
//! that lead to the cadences heard, which are found from them (`offers::order::look_back`).

use crate::heard::Heard;
use crate::offers::config::{OFFER_LAG, OfferConfig};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::affordable_labels;
use crate::offers::offered::reasons::Question;
use crate::offers::order::look_back::{LookBack, LookBacks, Ranked};
use crate::offers::order::returning::{Returning, returning};
use crate::offers::order::{KeyFits, Moment, SegmentsHeard};
use crate::rules::key::group_boundary::{LOOK_AHEAD, begins_group};
use crate::theory::label::Label;
use std::sync::Arc;

/// The stretches in which the moment heard lies that lead to a cadence heard since, or at the moment itself, in the order of the
/// cadences, where they change the order of the keys, `keys` before (`LookBacks::leading`).
pub fn leading(heard: &Heard, keys: &KeyFits, config: &OfferConfig) -> Vec<LookBack> {
    let rank = |at: usize| ranked(&heard.when(at, f64::INFINITY), config);
    look_backs(heard, config).leading((heard.slices(), heard.now()), keys, &rank)
}

/// The names of the chords of the moment heard in the keys to whose dominants they lead (`offers::order::led_to`), as applied to the
/// chords that they go to (`offers::order::applied_to`), or as others that sound like them (`offers::order::by_resolution`). Each comes
/// with the reading it renames, where `own` are the readings of the moment as `ranked_of` ranks them.
pub fn led_to(
    heard: &Heard,
    own: &Option<Arc<Ranked>>,
    config: &OfferConfig,
) -> Vec<(Label, Label, Question)> {
    let rank = |at: usize| ranked(&heard.when(at, f64::INFINITY), config);
    let (look_backs, place) = (look_backs(heard, config), (heard.slices(), heard.now()));
    let own = own.as_deref();
    let led = look_backs.led_to(place, own, &rank).into_iter();
    let mut named: Vec<_> = led.map(|(name, renamed, led)| (name, renamed, Question::LeadsTo(led))).collect();
    let applied = look_backs.applied_to(place, own, &rank).into_iter();
    let applied = applied.map(|(name, renamed, goes)| (name, renamed, Question::AppliedTo(goes)));
    let resolved = look_backs.by_resolution(place, own, &rank).into_iter();
    let resolved = resolved.map(|(name, renamed, goes)| (name, renamed, Question::ByResolution(goes)));
    for (name, renamed, question) in applied.chain(resolved) {
        if !named.iter().any(|(other, _, _)| *other == name) {
            named.push((name, renamed, question));
        }
    }
    named
}

/// The chord heard on both sides of the moment heard that it may only decorate, if any (`offers::order::returning`), by the chord ranked
/// first at each slice before the listener goes back. A slice before the moment counts as it was heard with no more music after it
/// than has been heard after the moment now, up to the delay after which readings count as settled. Which reader asks, and with what
/// delay, makes no difference: only the music heard does.
pub fn returning_around(heard: &Heard, config: &OfferConfig) -> Option<Returning> {
    let (slices, now) = (heard.slices(), heard.now());
    if now == heard.last() {
        return None;
    }
    let has_passed = |lag: &f64| heard.is_over() || slices[now].start + lag < heard.end() - 1e-6;
    let before = [OFFER_LAG, config.settled_lag].into_iter().filter(has_passed).fold(0.0, f64::max);
    let lag = |at: usize| if at < now { before } else { f64::INFINITY };
    let chord_at =
        |at: usize| ranked(&heard.when(at, lag(at)), config)?.first_labels().next().map(Label::chord);
    returning(slices, now, chord_at)
}

fn look_backs(heard: &Heard, config: &OfferConfig) -> Arc<LookBacks> {
    let bass = |at: usize| Some(heard.bass_memory(at)?.held?.tpc);
    let find = || {
        let basses = (0..heard.slices().len()).map(bass).collect();
        let slices = heard.slices();
        let is_judged = |at: usize| heard.is_over() || slices[at].start + LOOK_AHEAD <= heard.end() + 1e-6;
        let groups = (0..slices.len()).map(|at| is_judged(at) && begins_group(slices, at)).collect();
        Arc::new(LookBacks::new(SegmentsHeard::shared(heard), basses, (groups, heard.is_over())))
    };
    heard.shared_pools().look_backs.get_or_build((heard.music(), config.offers()), find)
}

/// The readings `labels` of the moment heard, which are those that `affordable_labels` gives it from `pool`, as they are ranked
/// before the listener goes back. Those of the pool that readings are offered from are kept for the other moments that ask
/// (`ranked`), so that they need not be found again.
pub fn ranked_of(
    heard: &Heard,
    pool: &OfferPool,
    labels: &[Label],
    config: &OfferConfig,
) -> Option<Arc<Ranked>> {
    let rank = || (!labels.is_empty()).then(|| Arc::new(Ranked::of(&Moment::alone(heard), labels)));
    match pool.has_futures() {
        true => heard.shared_pools().ranked.get_or_find(heard, config, rank),
        false => rank(),
    }
}

/// The readings of the moment heard, as they are ranked before the listener goes back, if any are offered.
fn ranked(heard: &Heard, config: &OfferConfig) -> Option<Arc<Ranked>> {
    if let Some(kept) = heard.shared_pools().ranked.get(heard, config) {
        return kept;
    }
    let pool = OfferPool::for_offers_once(heard, config)?;
    let _ordering = crate::engine::unscored::ordering();
    let labels = affordable_labels(heard, &pool, config);
    ranked_of(heard, &pool, &labels, config)
}
