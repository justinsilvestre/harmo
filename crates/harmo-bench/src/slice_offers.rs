//! What is offered at each slice of a piece, read one moment at a time so that the readers of a moment share the
//! pools the readings are offered from (`OfferPool::for_offers`), each built once.

use crate::layer::judged::{HeldItem, HeldReadings, SourcedItem, layer_readings_sourced};
use crate::offered::contexts::{HeldPaths, Offer, first_frames};
use crate::runner::EvalConfig;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::key_status::{KeyStatus, key_status_with};
use harmo::offers::layer::LayerOffers;
use harmo::offers::layer::heard::{layer_offers_heard, layer_offers_of_whole};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_given_at;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// What is offered at each slice, one entry for each slice.
#[derive(Default)]
pub struct SliceOffers {
    /// The readings offered at the time, each with the readings held that give it the moment.
    pub offered: Vec<Vec<Offer>>,
    /// The readings offered once settled, each with the readings held that give it the moment.
    pub offered_settled: Vec<Vec<Offer>>,
    /// For each reading offered once settled, the place of the reading it is an option of (`offered_readings_at`).
    pub offered_settled_places: Vec<Vec<usize>>,
    /// The keys, chords and numerals offered one layer at a time once settled.
    pub layers: Vec<LayerOffers>,
    /// The readings that stand for each key and each chord offered by layer once settled.
    pub layer_readings: Vec<(Vec<HeldItem>, Vec<HeldItem>)>,
    /// Whether the key is open or settled at the time.
    pub key_status: Vec<Option<KeyStatus>>,
}

impl SliceOffers {
    /// Reads what is offered at each slice at the time, by `config`, and once settled, by `settled`, for a piece of
    /// `count` frames.
    pub fn read(
        analysis: &Analysis,
        slices: &[Slice],
        (config, settled): (&EvalConfig, &EvalConfig),
        count: usize,
    ) -> SliceOffers {
        let mut offers = SliceOffers::default();
        let frames = first_frames(slices, count);
        let reach = config.judging().pivot_frames + 1;
        for at in 0..slices.len() {
            let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
            let now = offered_given_at(analysis, slices, at, &config.offers);
            let held = held_from(&heard, &config.offers);
            let mut paths = HeldPaths::new(heard, analysis, (&frames, reach));
            offers.offered.push(
                now.iter().map(|(given, label, _)| offer(&mut paths, held.as_ref(), given, *label)).collect(),
            );
            offers.key_status.push(key_status_with(&heard, &config.offers));
            let mut readings = offered_given_at(analysis, slices, at, &settled.offers);
            if let Some(seed) = config.offer_order {
                permute(&mut readings, seed ^ at as u64);
            }
            let labels: Vec<Label> = readings.iter().map(|&(_, label, _)| label).collect();
            let heard_settled = Heard::at(analysis, slices, at, settled.offers.offer_lag);
            let held = held_from(&heard_settled, &settled.offers);
            let mut paths = HeldPaths::new(heard_settled, analysis, (&frames, reach));
            let whole: Vec<Offer> = readings
                .iter()
                .map(|(given, label, _)| offer(&mut paths, held.as_ref(), given, *label))
                .collect();
            let layers = match settled.offers.offers_by_states(&heard_settled) {
                true => layer_offers_of_whole(&labels),
                false => layer_offers_heard(&heard_settled, &settled.offers),
            };
            let (keys, chords, mut holders) =
                layer_readings_sourced(&heard_settled, settled, (&labels, &layers));
            if let Some(seed) = settled.offers.pool_order {
                permute(&mut holders, seed ^ at as u64);
            }
            let mut held_items = |items: Vec<SourcedItem>| -> Vec<HeldItem> {
                let item = |item: SourcedItem| -> HeldItem {
                    // The reading a key or chord is drawn from is judged within the paths that the reading it is
                    // drawn from is judged within where it is offered whole, or else within the path of each
                    // hypothesis held that gives it the moment.
                    let held_key = |(label, judged, source): (Label, _, Label)| {
                        let givers = match readings.iter().find(|(_, l, _)| *l == source) {
                            Some((given, _, _)) => givers(&heard_settled, held.as_ref(), given, source),
                            None => {
                                holders.iter().filter(|(_, l)| *l == Some(source)).map(|(h, _)| *h).collect()
                            }
                        };
                        (paths.offer(givers, label), judged)
                    };
                    item.into_iter().map(held_key).collect()
                };
                items.into_iter().map(item).collect()
            };
            let (mut keys, mut chords) = (held_items(keys), held_items(chords));
            if let Some(seed) = config.offer_order {
                let seed = seed ^ (at as u64).rotate_left(32);
                keys.iter_mut().chain(&mut chords).for_each(|item| permute(item, seed));
                permute(&mut keys, seed.wrapping_add(1));
                permute(&mut chords, seed.wrapping_add(2));
            }
            offers.layer_readings.push((keys, chords));
            offers.layers.push(layers);
            offers.offered_settled_places.push(readings.iter().map(|&(_, _, place)| place).collect());
            offers.offered_settled.push(whole);
        }
        offers
    }
}

/// Returns a reading offered from `given`, judged within the path of each hypothesis held that gives it (`givers`).
fn offer(
    paths: &mut HeldPaths,
    held: Option<&HeldReadings>,
    given: &[KeyHypothesisId],
    label: Label,
) -> Offer {
    let givers = givers(paths.heard(), held, given, label);
    paths.offer(givers, label)
}

/// Returns the hypotheses held from which the default engine offers the readings of the moment heard, those within
/// the offer margin, each with its reading of the moment; `None` in the search that holds a listener state, which
/// gives every hypothesis each reading is offered from (`offered_given_at`).
fn held_from(heard: &Heard, config: &OfferConfig) -> Option<HeldReadings> {
    if config.offers_by_states(heard) {
        return None;
    }
    let pool = OfferPool::for_offers(heard, config)?;
    let within = pool.within(heard, config.offer_margin);
    let mut held: HeldReadings = within.map(|h| (h, heard.reading_at(h, heard.now()))).collect();
    if let Some(seed) = config.pool_order {
        permute(&mut held, seed ^ heard.now() as u64);
    }
    Some(held)
}

/// Returns the hypotheses within whose readings of the piece a reading offered from `given` is judged, the best
/// verdict counting. In the search that holds a listener state, they are those it is offered from: each state or
/// past that holds it, or for another answer to an open question, each that holds a reading it answers. In the
/// default engine, which offers a reading from one hypothesis, they are every hypothesis within the offer margin
/// that gives the moment `label`, and the one it is offered from if it gives it; a label that none of them gives,
/// such as one an offer rule adds, stands in place of the label of the one it is offered from, in its reading and
/// in that of every hypothesis within the margin that gives the moment the same label. Neither set depends on the
/// order in which the hypotheses are held.
fn givers(
    heard: &Heard,
    held: Option<&HeldReadings>,
    given: &[KeyHypothesisId],
    label: Label,
) -> Vec<KeyHypothesisId> {
    let Some(held) = held else { return given.to_vec() };
    let holder = given[0];
    let own = heard.reading_at(holder, heard.now());
    let giving = |label: Label| -> Vec<KeyHypothesisId> {
        let held = held.iter().filter(|(h, l)| *l == Some(label) && *h != holder).map(|(h, _)| *h);
        (own == Some(label)).then_some(holder).into_iter().chain(held).collect()
    };
    let mut givers = giving(label);
    if givers.is_empty() {
        givers = own.map_or(vec![], giving);
    }
    if givers.is_empty() {
        givers.push(holder);
    }
    givers
}

/// Returns the readings offered at each frame of a piece of `count` frames by `config`, each with the readings
/// held that give it the moment.
pub fn offers_by_frame(
    analysis: &Analysis,
    slices: &[Slice],
    count: usize,
    config: &EvalConfig,
) -> Vec<Vec<Offer>> {
    let frames = first_frames(slices, count);
    let reach = config.judging().pivot_frames + 1;
    let per_slice: Vec<Vec<Offer>> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
            let offered = offered_given_at(analysis, slices, at, &config.offers);
            let held = held_from(&heard, &config.offers);
            let mut paths = HeldPaths::new(heard, analysis, (&frames, reach));
            offered.iter().map(|(given, label, _)| offer(&mut paths, held.as_ref(), given, *label)).collect()
        })
        .collect();
    crate::runner::slice_values_by_frame(slices, count, &per_slice)
}

/// Puts the items in another order, the same for the same seed: a test of the checks lists the readings offered so,
/// to show that no figure depends on the order (`EvalConfig::offer_order`).
fn permute<T>(items: &mut [T], seed: u64) {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for last in (1..items.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        items.swap(last, (state % (last as u64 + 1)) as usize);
    }
}
