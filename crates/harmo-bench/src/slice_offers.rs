//! What is offered at each slice of a piece, read one moment at a time so that the readers of a moment share the
//! pools the readings are offered from (`OfferPool::for_offers`), each built once.

use crate::judging_point::{ByPoint, JudgingPoint};
use crate::layer::judged::{HeldItem, SourcedItem, layer_readings_sourced, layer_verdicts_held};
use crate::offered::contexts::{HeldPaths, Offer, first_frames};
use crate::offered::ways::Kept;
use crate::practical::Kind;
use crate::practical::key::Judged;
use crate::practical::tally::{OfferedVerdict, PieceExperts};
use crate::runner::{BenchPiece, EvalConfig};
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::offers::key_status::{KeyStatus, key_status_with};
use harmo::offers::layer::LayerOffers;
use harmo::offers::layer::heard::layer_offers_of_whole;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::by_states::Given;
use harmo::offers::offered::closure::{OfferedHearing, hear_offered};
use harmo::offers::offered::holders::offered_given_at;
use harmo::offers::offered::key_changes::{OfferedKeyChange, offered_key_changes};
use harmo::offers::order::tied_groups;
use harmo::offers::preferred::preferred;
use harmo::offers::preferred::reasons::Because;
use harmo::theory::label::Label;

/// What is offered at each slice, one entry for each slice, with the verdicts on it at each frame. A moment is judged as
/// soon as it is read, since thousands of readings of the piece may stand behind what it offers.
#[derive(Default)]
pub struct SliceOffers {
    /// The readings offered at the time.
    pub offered: Vec<Vec<Label>>,
    /// The verdict on each at each frame.
    pub kinds: Vec<Vec<Kind>>,
    /// Whether the key is open or settled at the time.
    pub key_status: Vec<Option<KeyStatus>>,
    /// What is offered as the readings stand at each judging point.
    pub judged: ByPoint<PointOffers>,
}

/// What is offered at each slice as the readings stand at one judging point, one entry for each slice.
#[derive(Default)]
pub struct PointOffers {
    /// The readings offered.
    pub offered: Vec<Vec<Label>>,
    /// The verdicts on each at each frame.
    pub verdicts: Vec<Vec<OfferedVerdict>>,
    /// For each reading offered, the place of the reading it is an option of (`offered_readings_at`).
    pub places: Vec<Vec<usize>>,
    /// For each reading offered, its group of consecutive readings that tie on every comparison of the order
    /// (`harmo::offers::order::tied_groups`).
    pub ties: Vec<Vec<usize>>,
    /// For each reading offered, why it is preferred, or `None` where it is only possible (`harmo::offers::preferred`).
    pub preferred: Vec<Vec<Option<Because>>>,
    /// The keys, chords and numerals offered one layer at a time.
    pub layers: Vec<LayerOffers>,
    /// The verdicts on each key and on each chord offered by layer at each frame.
    pub key_verdicts: Vec<Vec<OfferedVerdict>>,
    pub chord_verdicts: Vec<Vec<OfferedVerdict>>,
    /// The cadences and phrase endings that the readings offered hear, or nothing where they are not measured.
    pub hearings: Vec<Vec<OfferedHearing>>,
    /// The key changes that they hear, or nothing where they are not measured.
    pub key_changes: Vec<OfferedKeyChange>,
}

impl SliceOffers {
    /// Reads what is offered at each slice of the piece at the time and at each judging point.
    pub fn read(
        analysis: &Analysis,
        piece: &BenchPiece,
        (config, experts): (&EvalConfig, &PieceExperts),
    ) -> SliceOffers {
        let (slices, count) = (&piece.slices, piece.analyses[0].1.len());
        let mut offers = SliceOffers::default();
        let frames = first_frames(slices, count);
        let (mut kept, mut kept_at) = (Kept::default(), ByPoint::<Kept>::default());
        let configs = ByPoint::from_fn(|point| point.config(config));
        for at in 0..slices.len() {
            let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
            let now = offered_given_at(analysis, slices, at, &config.offers);
            let pool = OfferPool::for_offers(&heard, &config.offers);
            let mut paths = HeldPaths::new(heard, pool.as_deref(), &frames, (piece, config, &mut kept));
            let now: Vec<Offer> =
                now.iter().map(|(given, _)| paths.offer(&given.givers(), given.label())).collect();
            offers.offered.push(now.iter().map(|offer| offer.label).collect());
            let (first, end) = (frames[at], frames[at + 1]);
            offers.kinds.extend(experts.offered_kinds_from(first, &vec![now; end - first]));
            offers.key_status.push(key_status_with(&heard, &config.offers));
            for point in JudgingPoint::ALL {
                let judged = offers.judged.at_mut(point);
                let judging = (configs.at(point), experts, kept_at.at_mut(point));
                judged.read_slice(analysis, (piece, &frames), at, judging);
                if config.measure_cadences {
                    let heard = Heard::at(analysis, slices, at, point.lag(&config.offers));
                    let heard = heard.with_bars(&piece.measures);
                    judged.key_changes.extend(offered_key_changes(std::iter::once(heard), &config.offers));
                    judged.hearings.extend(hear_offered(std::iter::once(heard), &config.offers));
                }
            }
        }
        offers
    }
}

impl PointOffers {
    /// Adds what is offered at the slice `at` by `config`, whose `offer_lag` is the judging point's.
    fn read_slice(
        &mut self,
        analysis: &Analysis,
        (piece, frames): (&BenchPiece, &[usize]),
        at: usize,
        (config, experts, kept): (&EvalConfig, &PieceExperts, &mut Kept),
    ) {
        let slices = &piece.slices;
        let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
        let mut readings = offered_given_at(analysis, slices, at, &config.offers);
        let offered: Vec<Given> = readings.iter().map(|(given, _)| given.clone()).collect();
        let mut preferred = preferred(&heard, &offered, &config.offers);
        if let Some(seed) = config.offer_order {
            permute(&mut readings, seed ^ at as u64);
            permute(&mut preferred, seed ^ at as u64);
        }
        let labels: Vec<Label> = readings.iter().map(|(given, _)| given.label()).collect();
        let pool = OfferPool::for_offers(&heard, &config.offers);
        let mut paths = HeldPaths::new(heard, pool.as_deref(), frames, (piece, config, kept));
        let whole: Vec<Offer> =
            readings.iter().map(|(given, _)| paths.offer(&given.givers(), given.label())).collect();
        let layers = layer_offers_of_whole(&labels);
        let (keys, chords, mut holders) = layer_readings_sourced(&heard, config, (&labels, &layers));
        if let Some(seed) = config.offers.pool_order {
            permute(&mut holders, seed ^ at as u64);
        }
        let mut held_items = |items: Vec<SourcedItem>| -> Vec<HeldItem> {
            let item = |item: SourcedItem| -> HeldItem {
                // The reading a key or chord is drawn from is judged within the paths that the reading it is
                // drawn from is judged within where it is offered whole, or else within the path of each
                // hypothesis held that gives it the moment.
                let held_key = |(label, judged, source): (Label, _, Label)| {
                    let givers = match readings.iter().find(|(given, _)| given.label() == source) {
                        Some((given, _)) => given.givers(),
                        None => holders.iter().filter(|(_, l)| *l == source).map(|(h, _)| *h).collect(),
                    };
                    (paths.offer(&givers, label), judged)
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
        let (first, end) = (frames[at], frames[at + 1]);
        let whole = vec![whole; end - first];
        let verdicts = experts.offered_verdicts_as((first, &whole), &|_, _| Judged::Alone);
        let held = |items: Vec<HeldItem>| {
            layer_verdicts_held(experts, (first, &vec![items; end - first]), (&whole, &verdicts))
        };
        self.key_verdicts.extend(held(keys));
        self.chord_verdicts.extend(held(chords));
        self.verdicts.extend(verdicts);
        self.layers.push(layers);
        self.places.push(readings.iter().map(|&(_, place)| place).collect());
        self.ties.push(tied_groups(&heard, &labels, &config.offers));
        self.preferred.push(preferred);
        self.offered.push(labels);
    }
}

/// Returns the readings offered at each frame of a piece of `count` frames by `config`, each with the readings
/// held that give it the moment.
pub fn offers_by_frame(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<Vec<Offer>> {
    offers_and_places_by_frame(analysis, piece, count, config).0
}

/// Returns what `offers_by_frame` returns, and for each reading offered the place of the reading it is an option of
/// (`offered_readings_at`).
pub fn offers_and_places_by_frame(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> (Vec<Vec<Offer>>, Vec<Vec<usize>>) {
    let slices = &piece.slices;
    let frames = first_frames(slices, count);
    let mut kept = Kept::default();
    let (offers, places): (Vec<Vec<Offer>>, Vec<Vec<usize>>) = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(analysis, slices, at, config.offers.offer_lag);
            let offered = offered_given_at(analysis, slices, at, &config.offers);
            let pool = OfferPool::for_offers(&heard, &config.offers);
            let mut paths = HeldPaths::new(heard, pool.as_deref(), &frames, (piece, config, &mut kept));
            let places = offered.iter().map(|&(_, place)| place).collect();
            (offered.iter().map(|(given, _)| paths.offer(&given.givers(), given.label())).collect(), places)
        })
        .unzip();
    use crate::runner::slice_values_by_frame;
    (slice_values_by_frame(slices, count, &offers), slice_values_by_frame(slices, count, &places))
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
