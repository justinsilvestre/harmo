//! What the hypotheses whose readings are offered at each moment hear there: the cadence that arrives at the
//! moment in each one's reading, and whether its division into phrases ends a phrase there.
//!
//! Each reading offered at a moment comes from the best hypothesis holding it (see `offered::holders`). That
//! hypothesis's reading has its own cadences, found by the cadence detector on its segments as heard by then,
//! and its own phrase endings, found by the phrase reader from those cadences and the score, or where the listener
//! states offer the readings, by the conditions of `readers::phrase::conditions`.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_holders;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::reader::judgments_heard;
use crate::readers::phrase::Evidence;
use crate::readers::phrase::conditions::{HeardCadence, ends_at_cadence, ends_phrase_now};
use crate::readers::phrase::listener::PhraseListener;
use crate::readers::phrase::score::Weights;
use crate::theory::label::Label;

/// What the hypothesis behind one reading offered at a moment hears at that moment.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedHearing {
    pub hypothesis: KeyHypothesisId,
    /// The reading offered.
    pub label: Label,
    /// Whether the reading is recalled from those offered at the time (see `offer::recalled::key`), so that its
    /// hypothesis belongs to the beam that offered it then.
    pub recalled: bool,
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
/// reading ranked first at the end is. The readings are offered as the bench offers them once settled, with the
/// reading recalled from those offered `config.offer_lag` quarter notes after the moment, unless
/// `config.recall_lag` names another delay.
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
    let offers = OfferConfig { recall_lag: config.recall_lag.or(Some(config.offer_lag)), ..config.clone() };
    let holders = offered_holders(heard, &pool, &offers);
    let lag = config.offer_lag;
    let judged = |judgment: &&Judgment| {
        heard.is_over() || heard.end() > heard.slices()[judgment.cadence().slice].start + lag + 1e-6
    };
    let hearings: Vec<(OfferedHearing, Vec<HeardCadence>)> = holders
        .into_iter()
        .map(|(hypothesis, label)| {
            let judgments = judgments_heard(heard, hypothesis, lag);
            let judgments: Vec<&Judgment> = judgments.iter().filter(judged).collect();
            let cadences: Vec<Cadence> = judgments.iter().map(|j| j.cadence()).collect();
            let cadence = cadences.iter().find(|c| c.slice == heard.now()).copied();
            let alternatives = judgments
                .iter()
                .flat_map(|j| j.alternatives.iter().map(Judgment::cadence))
                .filter(|c| c.slice == heard.now())
                .collect();
            let recalled = !pool.hypotheses.contains(&hypothesis);
            let hearing = OfferedHearing {
                hypothesis,
                label,
                recalled,
                cadence,
                alternatives,
                ends_phrase: false,
                cadences,
            };
            (hearing, judgments.iter().flat_map(|j| heard_cadences(j)).collect::<Vec<_>>())
        })
        .collect();
    if config.offers_by_states(heard) {
        return hearings
            .into_iter()
            .map(|(hearing, cadences)| by_conditions(heard, hearing, &cadences))
            .collect();
    }
    let hearings: Vec<OfferedHearing> = hearings.into_iter().map(|(hearing, _)| hearing).collect();
    let lists: Vec<&[Cadence]> = hearings.iter().map(|h| h.cadences.as_slice()).collect();
    let endings = ends_phrase(heard, &lists, &config.phrase_weights);
    hearings
        .into_iter()
        .zip(endings)
        .map(|(hearing, ends_phrase)| OfferedHearing {
            ends_phrase,
            alternatives: if ends_phrase { hearing.alternatives.clone() } else { vec![] },
            ..hearing
        })
        .collect()
}

/// The cadence of a judgment and the half cadence it may be heard to make in its place, each as the phrase endings
/// read it.
fn heard_cadences(judgment: &Judgment) -> impl Iterator<Item = HeardCadence> + '_ {
    let cadence = judgment.cadence();
    let alternatives = judgment
        .alternatives
        .iter()
        .map(move |alternative| HeardCadence { cadence: alternative.cadence(), tonic: Some(cadence.slice) });
    std::iter::once(HeardCadence { cadence, tonic: None }).chain(alternatives)
}

/// Marks whether the reading of a hearing ends a phrase at the moment, by the conditions alone, and keeps each half
/// cadence heard in place of an authentic cadence only where it ends a phrase.
fn by_conditions(heard: &Heard, hearing: OfferedHearing, cadences: &[HeardCadence]) -> OfferedHearing {
    let ends_phrase = ends_phrase_now(heard, hearing.hypothesis, cadences);
    let is_heard = |alternative: &Cadence| {
        let mut heard_as = cadences.iter().filter(|c| c.tonic.is_some() && c.cadence == *alternative);
        heard_as.any(|c| ends_at_cadence(heard, c))
    };
    let alternatives = hearing.alternatives.iter().filter(|a| is_heard(a)).copied().collect();
    OfferedHearing { ends_phrase, alternatives, ..hearing }
}

/// Returns, for each list of cadences, whether the phrase reader, hearing the music heard so far with those
/// cadences from the start, holds a division that ends a phrase at the moment. Readings that hear the same
/// cadences share one reader.
fn ends_phrase(heard: &Heard, lists: &[&[Cadence]], weights: &Weights) -> Vec<bool> {
    let mut found: Vec<(&[Cadence], bool)> = Vec::new();
    for list in lists {
        if !found.iter().any(|(seen, _)| seen == list) {
            let mut listener = PhraseListener::weighing(Evidence::ALL, *weights);
            listener.hear(heard, list, heard.last());
            found.push((list, listener.endings_held(heard).contains(&heard.now())));
        }
    }
    lists.iter().map(|list| found.iter().find(|(seen, _)| seen == list).expect("heard above").1).collect()
}
