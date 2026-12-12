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
/// from the latest beam heard. In the search that holds a listener state, they are the keys, chords and numerals
/// of the readings offered whole: a layer's shortfall is a score, and score decides nothing that is offered.
pub fn layer_offers_heard(heard: &Heard, config: &OfferConfig) -> LayerOffers {
    let Some(pool) = OfferPool::for_offers(heard, config) else {
        return LayerOffers::default();
    };
    if config.offers_by_states(heard) {
        let mut offers = LayerOffers::default();
        add_whole_readings(&mut offers, &offered_from(heard, &pool, config));
        return offers;
    }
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
/// In the search that holds a listener state, a past's key and chord are offered by layer only as part of a
/// reading offered whole, where the notes heard judge it (`add_whole_readings`), not by its shortfall: its standing
/// is a score, and the gap tells nothing about a past.
pub fn layer_offers_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> LayerOffers {
    let (best, close) = candidates_from(heard, pool, config);
    let pasts_by_shortfall = !heard.merged().at_every_slice;
    let close = close.into_iter().filter(|&h| pasts_by_shortfall || !pool.is_merged(h));
    let readings = close.filter_map(|n| Some((pool.score(heard, n), heard.reading_at(n, heard.now())?)));
    layer_offers(&readings.collect::<Vec<_>>(), best, &config.layer_limits())
}

/// Returns the best score of the latest beam heard and the hypotheses of that beam whose readings may be
/// offered one layer at a time: those within the largest layer margin of the best, best first.
pub fn layer_candidates(heard: &Heard, config: &OfferConfig) -> Option<(f32, Vec<KeyHypothesisId>)> {
    let pool = OfferPool::for_offers(heard, config)?;
    Some(candidates_from(heard, &pool, config))
}

/// Returns the best score of `pool` and its hypotheses within the largest layer margin of the best.
fn candidates_from(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> (f32, Vec<KeyHypothesisId>) {
    if config.offers_by_states(heard) {
        return (pool.best, pool.hypotheses.clone());
    }
    let limits = config.layer_limits();
    let reach = limits.key_margin.max(limits.chord_margin).max(limits.numeral_margin);
    (pool.best, pool.within(heard, reach).collect())
}

/// A chord offered by layer, with the step that added it, its shortfall, whether only merged pasts hold it within the
/// chord margin, and whether the notes of the moment support it.
pub type LayerChordSource = (ChordName, &'static str, f32, bool, bool);

/// A step of `layer_offers_heard` that adds chords, by name.
type LayerStep<'a> = (&'static str, &'a dyn Fn(&mut LayerOffers));

/// Returns the chords that `layer_offers_heard` offers, in its order, each with the step that added it, the shortfall
/// of the best hypothesis holding it (infinite where none is held), whether every holder within the chord margin
/// is a merged past, and whether the notes of the moment support the best holder's chord: for diagnosis.
pub fn layer_chord_sources(heard: &Heard, config: &OfferConfig) -> Vec<LayerChordSource> {
    let Some(pool) = OfferPool::for_offers(heard, config) else { return vec![] };
    let by_states = config.offers_by_states(heard);
    let mut offers = if by_states { LayerOffers::default() } else { layer_offers_from(heard, &pool, config) };
    let mut sources: Vec<&'static str> = vec!["margin"; offers.chords.len()];
    let steps: [LayerStep; 6] = [
        ("figure", &|o| add_figures(o, (heard, &pool), config)),
        ("rootless", &|o| add_rootless(o, (heard, &pool), config)),
        ("triad", &|o| add_triad(o, (heard, &pool), config)),
        ("arpeggio", &|o| add_arpeggio(o, (heard, &pool), config)),
        ("moment_bass", &|o| add_moment_bass(o, (heard, &pool), config)),
        ("sixth", &|o| add_sixth(o, (heard, &pool), config)),
    ];
    for (name, step) in steps.into_iter().filter(|_| !by_states) {
        step(&mut offers);
        sources.resize(offers.chords.len(), name);
    }
    if !by_states {
        add_parallel_key(&mut offers, (heard, &pool));
        add_tonicized_key(&mut offers, (heard, &pool));
    }
    sources.resize(offers.chords.len(), "?");
    add_whole_readings(&mut offers, &offered_from(heard, &pool, config));
    sources.resize(offers.chords.len(), "whole");
    let notes = crate::offers::evidence::notes::MomentNotes::of(heard);
    let margin = config.layer_limits().chord_margin;
    offers
        .chords
        .iter()
        .zip(sources)
        .map(|(&chord, source)| {
            let holders: Vec<(KeyHypothesisId, f32, Label)> = pool
                .hypotheses
                .iter()
                .filter_map(|&h| Some((h, pool.score(heard, h), heard.reading_at(h, heard.now())?)))
                .filter(|(_, _, l)| ChordName::of(l) == chord)
                .collect();
            let best = holders.iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let shortfall = best.map_or(f32::INFINITY, |b| pool.best - b.1);
            let within: Vec<_> = holders.iter().filter(|(_, s, _)| pool.best - s <= margin).collect();
            let merged_only = !within.is_empty() && within.iter().all(|(h, _, _)| pool.is_merged(*h));
            let support = best.is_some_and(|(_, _, l)| notes.supports_at_moment(l));
            (chord, source, shortfall, merged_only, support)
        })
        .collect()
}
