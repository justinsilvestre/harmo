//! What the readings offered at each moment hear there: the cadences that arrive at the moment, and whether a phrase ends
//! there.
//!
//! A reading is offered from every hypothesis that holds it (see `offered::holders`), and each may have been come to by
//! many histories (see `offered::histories`). The reading hears each cadence that some history of it hears, and ends a phrase
//! where some history of it does, by the conditions of `readers::phrase::conditions`.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::histories::Histories;
use crate::offers::offered::holders::offered_given;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::arrival::HeardArrival;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::phrase::conditions::{ends_at_arrival, ends_group};
use crate::theory::label::Label;

/// What a reading offered at a moment hears at that moment.
#[derive(Clone, Debug)]
pub struct OfferedHearing {
    /// The first hypothesis that the reading is offered from.
    pub hypothesis: KeyHypothesisId,
    /// The reading offered.
    pub label: Label,
    /// The cadences arriving at the moment that some history of the reading hears, each as the first to hear it does.
    pub cadences: Vec<Judgment>,
    /// Whether some history of the reading ends a phrase at the moment.
    pub ends_phrase: bool,
    /// PROBE
    pub tally: Vec<(KeyHypothesisId, usize, Label, Option<Judgment>)>,
}

impl OfferedHearing {
    /// Returns every cadence that the reading hears arriving at the moment.
    pub fn cadences_now(&self) -> impl Iterator<Item = Cadence> + '_ {
        self.cadences.iter().map(Judgment::cadence)
    }

    fn add(&mut self, there: &HeardThere) {
        for judgment in &there.cadences {
            if !self.cadences_now().any(|cadence| cadence == judgment.cadence()) {
                self.cadences.push(judgment.clone());
            }
        }
        self.ends_phrase |= there.ends_phrase;
    }
}

/// What the histories of one hypothesis hear at a moment.
struct HeardThere {
    cadences: Vec<Judgment>,
    ends_phrase: bool,
}

/// Returns, for each moment, what each reading offered there hears at it, in the order the readings are offered. Each
/// moment is heard as given, usually two bars after it begins, and a cadence counts once the music `config.offer_lag`
/// quarter notes after its arrival has been heard.
pub fn hear_offered<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    config: &OfferConfig,
) -> Vec<Vec<OfferedHearing>> {
    let mut histories = Histories::new(config);
    moments.map(|heard| hear_moment(&heard, &mut histories, config)).collect()
}

fn hear_moment(heard: &Heard, histories: &mut Histories, config: &OfferConfig) -> Vec<OfferedHearing> {
    let given =
        OfferPool::for_offers(heard, config).map_or(vec![], |pool| offered_given(heard, &pool, config));
    histories.go_on(heard.now(), given.iter().map(|given| given.label()).collect());
    let _unscored = crate::engine::unscored::forbid(true);
    let mut found: FastHashMap<KeyHypothesisId, HeardThere> = FastHashMap::default();
    given
        .into_iter()
        .map(|given| {
            let (givers, label, hypothesis) = (given.givers(), given.label(), given.first());
            let mut hearing = OfferedHearing { hypothesis, label, cadences: vec![], ends_phrase: false, tally: vec![] };
            for &giver in &givers {
                hearing.add(found.entry(giver).or_insert_with(|| hear(heard, histories, giver, config)));
            }
            if !hearing.cadences.is_empty() && std::env::var_os("HARMO_TALLY").is_some() {
                for giver in givers {
                    hearing.tally.extend(histories.tally(heard, giver).into_iter().map(|(_, d, l, j)| (giver, d, l, j)));
                }
            }
            hearing
        })
        .collect()
}

/// What the histories of `hypothesis` hear at the moment. A phrase ends at a cadence that arrives there, by
/// `ends_at_arrival`, and at the end of a group, unless the chord of the moment brought a cadence whose ending it is.
fn hear(
    heard: &Heard,
    histories: &mut Histories,
    hypothesis: KeyHypothesisId,
    config: &OfferConfig,
) -> HeardThere {
    let (slices, now) = (heard.slices(), heard.now());
    let is_judged = heard.is_over() || heard.end() > slices[now].start + config.offer_lag + 1e-6;
    let cadences = if is_judged { histories.cadences(heard, hypothesis) } else { vec![] };
    let ends_there = |cadence: &HeardArrival| ends_at_arrival(heard, cadence);
    let ends_phrase = cadences.iter().any(ends_there)
        || ends_group(heard, now)
            && histories.begins_without(heard, hypothesis, |cadence| {
                cadence.judgment.cadence().slice < now && ends_there(cadence)
            });
    HeardThere { cadences: cadences.into_iter().map(|cadence| cadence.judgment).collect(), ends_phrase }
}
