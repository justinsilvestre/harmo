//! The readings offered at the slices heard, as they are ranked before the listener goes back from any cadence, and the stretches
//! that lead to the cadences heard, which are found from them (`offers::order::look_back`).

use crate::heard::Heard;
use crate::offers::config::{OFFER_LAG, OfferConfig};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::affordable_labels;
use crate::offers::offered::reasons::Question;
use crate::offers::order::cost::Limit;
use crate::offers::order::look_back::{LookBack, LookBacks, Ranked};
use crate::offers::order::over_its_root::{OverItsRoot, over_its_root};
use crate::offers::order::returning::{Returning, returning};
use crate::offers::order::{KeyFits, Moment, SegmentsHeard};
use crate::offers::order::{bare_root, goes_on, real_bass};
use crate::rules::key::group_boundary::{LOOK_AHEAD, begins_group};
use crate::theory::label::Label;
use std::cell::OnceCell;
use std::sync::Arc;

/// The stretches in which the moment heard lies that lead to a cadence heard since, or at the moment itself, in the order of the
/// cadences, where they change the order of the keys, `keys` before (`LookBacks::leading`).
pub fn leading(heard: &Heard, keys: &KeyFits, config: &OfferConfig) -> Vec<LookBack> {
    let rank = |at: usize| ranked(&heard.when(at, f64::INFINITY), config);
    look_backs(heard, config).leading((heard.slices(), heard.now()), keys, &rank)
}

/// The names of the chords of the moment heard in the keys to whose dominants they lead (`offers::order::led_to`), as applied to the
/// chords that they go to (`offers::order::applied_to`), as others that sound like them (`offers::order::by_resolution`), or over their
/// real bass (`offers::order::real_bass`). The chords that go on at the moment (`offers::order::goes_on`) and those stated by their root
/// alone (`offers::order::bare_root`) come with them. Each comes with the reading it renames, where `own` are the readings of the moment as
/// `ranked_of` ranks them. Unless `every` is set, names are left out that would be dropped in the end: those among `own` already, and
/// those that cost too much beside them (`Limit`).
pub fn led_to(
    heard: &Heard,
    own: &Option<Arc<Ranked>>,
    every: bool,
    config: &OfferConfig,
) -> Vec<(Label, Label, Question)> {
    let rank = |at: usize| ranked(&heard.when(at, f64::INFINITY), config);
    let (look_backs, place) = (look_backs(heard, config), (heard.slices(), heard.now()));
    let (readings, own) = (own, own.as_deref());
    let resolved = look_backs.by_resolution(place, own, &rank);
    let kept: Vec<Label> = own.iter().flat_map(|own| own.labels()).copied().collect();
    let (moment, limit) = (OnceCell::new(), OnceCell::new());
    // A chord that sounds like another may leave fewer notes unexplained than any kept, which changes what the others cost.
    let every = every || !resolved.is_empty();
    let is_beyond = |name: &Label| {
        let moment = moment.get_or_init(|| Moment::alone(heard));
        limit.get_or_init(|| Limit::of(moment, &kept)).is_beyond(name)
    };
    let is_wanted = |name: &Label| every || !kept.contains(name) && !is_beyond(name);
    let led = look_backs.led_to(place, own, &rank, &is_wanted).into_iter();
    let mut named: Vec<_> = led.map(|(name, renamed, led)| (name, renamed, Question::LeadsTo(led))).collect();
    let applied = look_backs.applied_to(place, own, &rank, &is_wanted).into_iter();
    let applied = applied.map(|(name, renamed, goes)| (name, renamed, Question::AppliedTo(goes)));
    let resolved = resolved.into_iter();
    let resolved = resolved.map(|(name, renamed, goes)| (name, renamed, Question::ByResolution(goes)));
    let preparing = look_backs.preparing(place, own, &rank, &is_wanted).into_iter();
    let preparing = preparing.map(|(name, renamed, goes)| (name, renamed, Question::Prepares(goes)));
    let around = ranked_around(heard, config);
    let beside = |at: usize| if at == place.1 { readings.clone() } else { around(at) };
    let real = real_bass::names(place.0, place.1, &beside).into_iter().filter(|(name, _, _)| is_wanted(name));
    let real = real.map(|(name, renamed, real)| (name, renamed, Question::RealBass(real)));
    let goes_on =
        goes_on::names(place.0, place.1, &beside).into_iter().filter(|(name, _, _)| is_wanted(name));
    let goes_on = goes_on.map(|(name, beside, goes_on)| (name, beside, Question::GoesOn(goes_on)));
    let moment_now = &place.0[place.1];
    let bare = own.iter().flat_map(|own| own.first_labels()).filter_map(|first| {
        Some((bare_root::bare_triad(first.key, moment_now)?, *first, Question::BareRoot))
    });
    let bare = bare.filter(|(name, _, _)| is_wanted(name));
    let others = real.chain(goes_on).chain(bare);
    for (name, renamed, question) in applied.chain(resolved).chain(preparing).chain(others) {
        if !named.iter().any(|(other, _, _)| *other == name) {
            named.push((name, renamed, question));
        }
    }
    named
}

/// The chord heard on both sides of the moment heard that it may only decorate, if any (`offers::order::returning`), by the chord ranked
/// first at each slice (`ranked_around`).
pub fn returning_around(heard: &Heard, config: &OfferConfig) -> Option<Returning> {
    let (slices, now) = (heard.slices(), heard.now());
    if now == heard.last() {
        return None;
    }
    let first_at = first_around(heard, config);
    returning(slices, now, |at| first_at(at).map(|label| label.chord()))
}

/// The dominant, or the tonic that a cadence brings, that is heard to go on over its root in the bass at the moment heard, if any
/// (`offers::order::over_its_root`), by the reading ranked first at each slice (`ranked_around`).
pub fn goes_on_over_root(heard: &Heard, config: &OfferConfig) -> Option<OverItsRoot> {
    over_its_root(heard.slices(), heard.now(), first_around(heard, config))
}

/// The reading ranked first at each slice around the moment heard (`ranked_around`).
fn first_around(heard: &Heard, config: &OfferConfig) -> impl Fn(usize) -> Option<Label> {
    let around = ranked_around(heard, config);
    move |at| around(at)?.first_labels().next().copied()
}

/// The readings at each slice around the moment heard, as they are ranked before the listener goes back. A slice before the moment
/// counts as it was heard with no more music after it than has been heard after the moment now, up to the delay after which readings
/// count as settled. Which reader asks, and with what delay, makes no difference: only the music heard does.
fn ranked_around(heard: &Heard, config: &OfferConfig) -> impl Fn(usize) -> Option<Arc<Ranked>> {
    let (slices, now) = (heard.slices(), heard.now());
    let has_passed = |lag: &f64| heard.is_over() || slices[now].start + lag < heard.end() - 1e-6;
    let before = [OFFER_LAG, config.settled_lag].into_iter().filter(has_passed).fold(0.0, f64::max);
    move |at| ranked(&heard.when(at, if at < now { before } else { f64::INFINITY }), config)
}

fn look_backs(heard: &Heard, config: &OfferConfig) -> Arc<LookBacks> {
    let bass = |at: usize| Some(heard.bass_memory(at)?.held?.tpc);
    let find = || {
        let basses = (0..heard.slices().len()).map(bass).collect();
        let slices = heard.slices();
        let is_judged = |at: usize| heard.is_over() || slices[at].start + LOOK_AHEAD <= heard.end() + 1e-6;
        let groups = (0..slices.len()).map(|at| is_judged(at) && begins_group(slices, at)).collect();
        Arc::new(LookBacks::new(
            SegmentsHeard::shared(heard),
            (basses, heard.shared_pools().roots_held(heard)),
            (groups, heard.is_over()),
        ))
    };
    heard.shared_pools().look_backs.get_or_build((heard.music(), config.readings()), find)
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
    // The roots are judged of the pool that readings are offered from, which has futures.
    debug_assert!(
        !pool.has_futures() || {
            let roots = heard.shared_pools().roots_held(heard)[heard.now()];
            labels.iter().all(|label| {
                roots.may_offer(label.chord())
                    && label.tonicized.is_none_or(|degree| roots.may_have_applied_to(degree, label.key))
            })
        }
    );
    let rank = || (!labels.is_empty()).then(|| Arc::new(Ranked::of(&Moment::alone(heard), labels)));
    match pool.has_futures() {
        true => heard.shared_pools().ranked.get_or_find(heard, config.readings(), rank),
        false => rank(),
    }
}

/// The readings of the moment heard, as they are ranked before the listener goes back, if any are offered.
fn ranked(heard: &Heard, config: &OfferConfig) -> Option<Arc<Ranked>> {
    if let Some(kept) = heard.shared_pools().ranked.get(heard, config.readings()) {
        return kept;
    }
    let pool = OfferPool::for_offers_once(heard, config)?;
    let _ordering = crate::engine::unscored::ordering();
    let labels = affordable_labels(heard, &pool, config);
    ranked_of(heard, &pool, &labels, config)
}
