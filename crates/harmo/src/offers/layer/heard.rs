//! The keys, chords and numerals offered for a moment one layer at a time.

use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::layer::{ChordName, LayerOffers};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_from;
use crate::score::slicing::Slice;
use crate::theory::label::Label;

/// Returns the keys, chords and numerals offered for slice `at` one layer at a time,
/// from the states a short time later (see `OfferConfig::offer_lag`).
pub fn layer_offers_at(
    analysis: &Analysis,
    slices: &[Slice],
    at: usize,
    config: &OfferConfig,
) -> LayerOffers {
    layer_offers_heard(&Heard::at(analysis, slices, at, config.offer_lag), config)
}

/// Returns the keys, chords and numerals of the slice heard now offered one layer at a time: those of the readings
/// offered whole.
pub fn layer_offers_heard(heard: &Heard, config: &OfferConfig) -> LayerOffers {
    let Some(pool) = OfferPool::for_offers(heard, config) else {
        return LayerOffers::default();
    };
    layer_offers_of_whole(&offered_from(heard, &pool, config))
}

/// Returns the offers by layer of the readings offered whole: their keys, chords and numerals, each once, in the
/// order of the readings.
pub fn layer_offers_of_whole(whole: &[Label]) -> LayerOffers {
    let mut offers = LayerOffers::default();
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
    offers
}

/// A chord offered by layer, with the step that added it, whether a hypothesis of the pool holds it, and whether the
/// notes of the moment support the first hypothesis holding it.
pub type LayerChordSource = (ChordName, &'static str, bool, bool);

/// Returns the chords that `layer_offers_heard` offers, in its order, each with the step that added it, whether a
/// hypothesis of the pool holds it, and whether the notes of the moment support the first one's chord: for diagnosis.
pub fn layer_chord_sources(heard: &Heard, config: &OfferConfig) -> Vec<LayerChordSource> {
    let Some(pool) = OfferPool::for_offers(heard, config) else { return vec![] };
    let offers = layer_offers_of_whole(&offered_from(heard, &pool, config));
    let notes = crate::offers::evidence::notes::MomentNotes::of(heard);
    let holder = |chord: ChordName| {
        let readings = pool.hypotheses.iter().filter_map(|&h| heard.reading_at(h, heard.now()));
        readings.into_iter().find(|label| ChordName::of(label) == chord)
    };
    let source = |&chord: &ChordName| {
        let first = holder(chord);
        (chord, "whole", first.is_some(), first.is_some_and(|label| notes.supports_at_moment(&label)))
    };
    offers.chords.iter().map(source).collect()
}
