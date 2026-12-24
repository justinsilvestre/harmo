//! What the readings offered at each moment hear there: the cadence that arrives at the moment in each, and whether its
//! division into phrases ends a phrase there.
//!
//! Each reading offered at a moment comes from the first hypothesis holding it (see `offered::holders`), which stores the
//! music up to the moment. The cadence detector reads its segments, and after them how the music goes on by the report
//! point (`ways_on`). Its phrase endings are found by the conditions of `readers::phrase::conditions`.

use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::offers::offered::ways_on::ways_on;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::detector::may_complete;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::reader::judgments_along;
use crate::readers::phrase::conditions::{HeardCadence, ends_at_cadence, ends_phrase_now, heard_cadences};
use crate::theory::label::Label;

/// What the hypothesis behind one reading offered at a moment hears at that moment.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedHearing {
    pub hypothesis: KeyHypothesisId,
    /// The reading offered.
    pub label: Label,
    /// The cadence that arrives at the moment in the hypothesis's reading, if one does.
    pub cadence: Option<Cadence>,
    /// The cadences arriving at the moment that the same reading may be heard to make in place of a later one:
    /// the half cadence on the dominant of an authentic cadence, where the dominant may end a phrase and the
    /// tonic begin the next.
    pub alternatives: Vec<Cadence>,
    /// Whether the hypothesis's division into phrases, as held by then, ends a phrase at the moment.
    pub ends_phrase: bool,
    /// The cadences of the hypothesis's reading as heard by then, in order of arrival.
    pub cadences: Vec<Cadence>,
}

impl OfferedHearing {
    /// Returns every cadence that the reading hears arriving at the moment: the one it hears, then those it
    /// may be heard to make in its place.
    pub fn cadences_now(&self) -> impl Iterator<Item = Cadence> + '_ {
        self.cadence.iter().chain(&self.alternatives).copied()
    }
}

/// Returns, for each moment, what the hypothesis behind each reading offered there hears at it, in the order
/// the readings are offered. Each moment is heard as given, usually two bars after it begins, and a cadence
/// counts once it has been judged on `config.offer_lag` quarter notes after its arrival, as one of the
/// reading ranked first at the end is.
pub fn hear_offered<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    config: &OfferConfig,
) -> Vec<Vec<OfferedHearing>> {
    moments.map(|heard| hear_moment(&heard, config)).collect()
}

fn hear_moment(heard: &Heard, config: &OfferConfig) -> Vec<OfferedHearing> {
    let Some(pool) = OfferPool::for_offers(heard, config) else {
        return vec![];
    };
    let holders = offered_holders(heard, &pool, config);
    let _unscored = crate::engine::unscored::forbid(true);
    holders.into_iter().map(|holder| hear_reading(heard, &pool, holder, config)).collect()
}

/// Returns what the reading `label`, offered from `hypothesis`, hears at the moment.
fn hear_reading(
    heard: &Heard,
    pool: &OfferPool,
    (hypothesis, label): (KeyHypothesisId, Label),
    config: &OfferConfig,
) -> OfferedHearing {
    let (slices, now, lag) = (heard.slices(), heard.now(), config.offer_lag);
    let is_judged = |slice: usize| heard.is_over() || heard.end() > slices[slice].start + lag + 1e-6;
    let segments: Vec<KeySegment> =
        heard.segments_of(hypothesis).iter().map(|s| heard.segment(s.hypothesis)).collect();
    let (last, before) = segments.split_last().expect("a hypothesis covers the moment");
    let opens = last.heard.start as usize == now;
    let ways = match opens && is_judged(now) && may_complete(before.last(), last) {
        true => ways_on((heard, pool, config), (hypothesis, before.last()), lag),
        false => vec![vec![*last]],
    };
    let along = judgments_along(before, &ways, slices, lag);
    let arriving = arriving_now(heard, &along);
    let earlier = along[0].iter().flat_map(heard_cadences).filter(|c| c.cadence.slice < now);
    let heard_so_far: Vec<HeardCadence> =
        earlier.filter(|c| is_judged(c.cadence.slice)).chain(arriving.iter().copied()).collect();
    let mut arriving = arriving.iter().map(|c| c.cadence);
    OfferedHearing {
        hypothesis,
        label,
        cadence: arriving.next(),
        alternatives: arriving.collect(),
        ends_phrase: ends_phrase_now(heard, hypothesis, &heard_so_far),
        cadences: heard_so_far.iter().filter(|c| c.tonic.is_none()).map(|c| c.cadence).collect(),
    }
}

/// Returns the cadences that a reading hears arriving at the moment, given its judgments along each of its ways on. A
/// half cadence heard in place of an authentic one counts only where it ends a phrase.
///
/// A cadence stands where one way on lets it be heard, since each goes through readings that the notes bear out, but a
/// cadence on a dominant only where every one does: one that goes on to the tonic, with the notes stating it, shows every
/// listener that the dominant was penultimate.
fn arriving_now(heard: &Heard, along: &[Vec<Judgment>]) -> Vec<HeardCadence> {
    let arriving = |judgments: &Vec<Judgment>| -> Vec<(HeardCadence, bool)> {
        let of_judgment = |judgment: &Judgment| {
            let is_on_dominant = judgment.arrives_on_dominant();
            let each = heard_cadences(judgment).map(move |c| (c, is_on_dominant || c.tonic.is_some()));
            each.collect::<Vec<_>>()
        };
        let each = judgments.iter().flat_map(of_judgment).filter(|(c, _)| c.cadence.slice == heard.now());
        each.filter(|(c, _)| c.tonic.is_none() || ends_at_cadence(heard, c)).collect()
    };
    let along: Vec<Vec<(HeardCadence, bool)>> = along.iter().map(arriving).collect();
    let is_in_every =
        |cadence: Cadence| along.iter().all(|way| way.iter().any(|(c, _)| c.cadence == cadence));
    let mut found: Vec<HeardCadence> = Vec::new();
    for &(cadence, is_on_dominant) in along.iter().flatten() {
        let is_new = !found.iter().any(|c| c.cadence == cadence.cadence);
        if is_new && (!is_on_dominant || is_in_every(cadence.cadence)) {
            found.push(cadence);
        }
    }
    found
}
