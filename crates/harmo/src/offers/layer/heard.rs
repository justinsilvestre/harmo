//! The keys, chords and numerals offered for a moment one layer at a time.

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::added::arpeggio::add_arpeggio;
use crate::offers::added::figure::add_figures;
use crate::offers::added::moment_bass::add_moment_bass;
use crate::offers::added::parallel_key::add_parallel_key;
use crate::offers::added::rootless::add_rootless;
use crate::offers::added::sixth::add_sixth;
use crate::offers::added::tonicized_key::add_tonicized_key;
use crate::offers::added::triad::add_triad;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers, layer_offers};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_from;
use crate::score::slicing::Slice;
use crate::theory::label::Label;

/// Returns the keys, chords and numerals offered for slice `at` one layer at a time,
/// from the beam a short time later (see `OfferConfig::offer_lag`).
pub fn layer_offers_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> LayerOffers {
    layer_offers_heard(&Heard::at(analysis, slices, at, config.offer_lag), config)
}

/// Returns the keys, chords and numerals of the slice heard now offered one layer at a time
/// from the latest beam heard.
pub fn layer_offers_heard(heard: &Heard, config: &OfferConfig) -> LayerOffers {
    let Some(pool) = OfferPool::heard(heard) else {
        return LayerOffers::default();
    };
    let mut offers = layer_offers_from(heard, &pool, config);
    add_figures(&mut offers, (heard, &pool), config);
    add_rootless(&mut offers, (heard, &pool), config);
    add_triad(&mut offers, (heard, &pool), config);
    add_arpeggio(&mut offers, (heard, &pool), config);
    add_moment_bass(&mut offers, (heard, &pool), config);
    add_sixth(&mut offers, (heard, &pool), config);
    add_parallel_key(&mut offers, (heard, &pool));
    add_tonicized_key(&mut offers, (heard, &pool));
    add_whole_readings(&mut offers, &offered_from(heard, &pool, config));
    offers
}

/// Adds to the offers by layer the key, the chord and the numeral of each reading offered whole,
/// beyond the limit on each layer's count, so that what is offered whole is offered by layer too.
fn add_whole_readings(offers: &mut LayerOffers, whole: &[Label]) {
    for label in whole {
        if !offers.keys.contains(&label.key) {
            offers.keys.push(label.key);
        }
        let chord = ChordName::of(label);
        if !offers.chords.contains(&chord) {
            offers.chords.push(chord);
        }
        if !offers.numerals.contains(label) {
            offers.numerals.push(*label);
        }
    }
}

/// Returns the keys, chords and numerals of the slice heard now that `pool` offers one layer at a time.
pub fn layer_offers_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> LayerOffers {
    let (best, close) = candidates_from(heard, pool, config);
    let readings =
        close.into_iter().filter_map(|n| Some((pool.score(heard, n), heard.reading_at(n, heard.now())?)));
    layer_offers(&readings.collect::<Vec<_>>(), best, &config.layer_limits())
}

/// Returns the best score of the latest beam heard and the hypotheses of that beam whose readings may be
/// offered one layer at a time: those within the largest layer margin of the best, best first.
pub fn layer_candidates(heard: &Heard, config: &OfferConfig) -> Option<(f32, Vec<KeyHypothesisId>)> {
    let pool = OfferPool::heard(heard)?;
    Some(candidates_from(heard, &pool, config))
}

/// Returns the best score of `pool` and its hypotheses within the largest layer margin of the best.
fn candidates_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> (f32, Vec<KeyHypothesisId>) {
    let limits = config.layer_limits();
    let reach = limits.key_margin.max(limits.chord_margin).max(limits.numeral_margin);
    (pool.best, pool.within(heard, reach).collect())
}
