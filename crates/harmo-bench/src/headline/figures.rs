//! The figures of `bench`'s default output, each a list of ratios of counts summed over a set's pieces,
//! read alike from a piece evaluated now and from a piece of a saved run.

use crate::judged_offers::JudgedOffers;
use crate::judging_point::JudgingPoint;
use crate::layer::coverage::LayerCoverage;
use crate::layer::judged::LayerAlternatives;
use crate::offered::counts::{LayerCounts, OfferedCounts};
use crate::offered::order::{ExpertRanks, FIRST_K, OrderCounts};
use crate::offered::preferred::PreferredCounts;
use crate::offered::shared_moments::{Shared, SharedMoments, Tally};
use crate::practical::ACCEPTABLE;
use crate::practical::counts::{CategoryCounts, PracticalCounts, by_category, not_acceptable};
use crate::report::PieceRecord;
use crate::report::practical::STANDARD_DELAY;
use crate::runner::PieceResult;
use crate::shared_reading::SharedReading;

/// The counts of one piece that the figures are read from. A saved run may lack some of them.
#[derive(Clone, Copy)]
pub struct PieceCounts<'a> {
    pub practical: Option<&'a PracticalCounts>,
    pub offered: Option<&'a OfferedCounts>,
    pub layers: Option<&'a LayerCoverage>,
    pub shared: Option<&'a SharedReading>,
    pub layer_alternatives: Option<&'a LayerAlternatives>,
    /// The counts behind the order figures, read from the lists offered (`OrderCounts::of_lists`). Neither a
    /// result nor a record holds them; `Headline` adds them.
    pub order: Option<&'a OrderCounts>,
    /// How the readings preferred compare with all those offered.
    pub preferred: Option<&'a PreferredCounts>,
    /// Where two experts differ and both their readings are offered, the doubtful readings above the lower of the two.
    pub expert_ranks: Option<&'a ExpertRanks>,
}

impl<'a> PieceCounts<'a> {
    /// Reads the counts of a piece evaluated now, its readings offered judged at `point`.
    pub fn of_result(result: &'a PieceResult, point: JudgingPoint) -> PieceCounts<'a> {
        PieceCounts::new(Some(&result.practical), Some(result.judged.at(point)))
    }

    /// Reads the counts of a piece of a saved run, its readings offered judged at `point`.
    pub fn of_record(record: &'a PieceRecord, point: JudgingPoint) -> PieceCounts<'a> {
        PieceCounts::new(record.practical.as_ref(), record.judged.at(point).as_ref())
    }

    fn new(practical: Option<&'a PracticalCounts>, judged: Option<&'a JudgedOffers>) -> PieceCounts<'a> {
        let experts = judged.and_then(|judged| judged.experts.as_ref());
        PieceCounts {
            practical,
            offered: judged.map(|judged| &judged.counts),
            layers: experts.map(|experts| &experts.layers),
            shared: experts.map(|experts| &experts.shared),
            layer_alternatives: judged.map(|judged| &judged.layers),
            order: None,
            preferred: judged.and_then(|judged| judged.preferred.as_ref()),
            expert_ranks: experts.and_then(|experts| experts.ranks.as_ref()),
        }
    }
}

/// Which layer of the readings offered a figure judges.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layer {
    Whole,
    Key,
    Chord,
}

/// Which of the readings offered a figure counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Among {
    Offered,
    Preferred,
}

/// A figure of the default output.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Figure {
    /// The best of the readings offered at each moment, by group.
    Best(Layer),
    /// The share of the music where some reading offered is right, written differently or defensible: whole
    /// reading, key alone, chord alone. The moments whose notes state no chord are left out and judged apart.
    Acceptable,
    /// The same share over the moments whose notes state no chord (`thin_texture`).
    ThinAcceptable,
    /// The readings offered that are not acceptable (against a tendency or unexplained), whatever their rank, per
    /// moment at which something is offered: whole readings, key alone, chord alone. Two runs are compared over the
    /// moments where both offer something (`is_over_shared_moments`).
    DoubtfulPerMoment,
    /// The share of the music where nothing is offered, whole or by layer, for information.
    NothingOffered,
    /// Each alternative beside the first reading offered, by group.
    Alternatives(Layer),
    /// The alternatives of each group per moment. Leaving out a whole reading changes the shares of the
    /// other alternatives but not their number per moment.
    AlternativesPerMoment(Layer),
    /// The mean number of readings offered at each moment.
    MeanOffered,
    /// The keys and chords offered by layer that are not acceptable, whatever their rank, per moment at which something
    /// is offered: key, chord. Two runs are compared as for `DoubtfulPerMoment`.
    LayerDoubtful,
    /// Where two experts differ, how often both their readings are offered, each layer offered on its own: key, chord,
    /// key and chord.
    BothOffered,
    /// Where two experts give the same reading, how often a reading offered is right or written differently:
    /// whole reading, key alone, chord alone.
    SharedKept,
    /// How much of the music has a reading that is not acceptable listed ahead of one that is, for information.
    /// Against a run that recorded the order at each moment, `Headline::values` pairs it by moment instead.
    Order,
    /// The same share, never paired by moment.
    OrderShare,
    /// How good the readings preferred are (`PREFERRED_COLUMNS`), or all the readings offered by the same figures.
    Preferred(Among),
    /// The reading held two quarter notes after each moment, by group.
    AtTime,
    /// The share of the music where a reading within the first k ranks of the readings offered is acceptable, readings
    /// that no comparison of the order tells apart sharing a rank: whole reading, key alone, chord alone, each for
    /// k = 1, 2, 3. Moments whose notes state no chord are left out, as in `Acceptable`.
    RankAcceptable,
    /// The mean number of readings within the first k ranks, for k = 1, 2, 3, over the same moments.
    RankReadings,
    /// Per moment at which an acceptable reading is offered, the readings in the ranks before the first rank that
    /// holds an acceptable one, all doubtful: whole reading, key alone, chord alone.
    RankDoubtfulBefore,
    /// A run shown beside another, at equal numbers of readings: the share of the music where a reading among its
    /// first n offered is acceptable, n being the number of readings within the other run's first k ranks at each
    /// moment, in expectation over the orders within this run's ranks (`EqualCounts`).
    EqualAcceptable,
    /// The mean number of readings so counted, for k = 1, 2, 3.
    EqualReadings,
    /// The expected share of the music where a reading among the first k offered is acceptable, over every order of
    /// the readings within each rank, all equally likely: whole reading, key alone, chord alone, each for
    /// k = 1, 2, 3. Moments whose notes state no chord are left out, as in `Acceptable`.
    FirstAcceptable,
    /// Per moment at which an acceptable reading is offered, the expected number of doubtful readings listed before the
    /// first acceptable one, over every order within each rank: whole reading, key alone, chord alone.
    DoubtfulBeforeAcceptable,
    /// How often a tie decides the first place, for information: the share of the music where the first group of
    /// readings that the order does not tell apart holds more than one reading, then, for the whole reading, the key
    /// alone and the chord alone, where it holds both an acceptable reading and one that is not. Moments whose notes
    /// state no chord are left out.
    FirstByChance,
    /// Where the doubtful readings of the whole reading stand among the acceptable ones, by rank, for information: the
    /// share of all doubtful readings offered ranked above every acceptable reading, level with the first, below it,
    /// and at moments with no acceptable reading. Moments whose notes state no chord are left out.
    DoubtfulStanding,
    /// For information, the share of the music where the first rank holds only doubtful readings: in all, where an
    /// acceptable reading is offered further down, and where none is offered. Moments whose notes state no chord are
    /// left out.
    FirstDoubtfulOnly,
    /// For information, of all doubtful readings offered, the share ranked above at least one acceptable reading of
    /// their moment. Readings in one rank are level, neither above nor below.
    DoubtfulAboveSome,
    /// For information, of all acceptable readings offered, the share ranked below at least one doubtful reading.
    AcceptableBelowSome,
    /// For information, the mean number of doubtful readings above an acceptable reading, over the acceptable
    /// readings offered.
    DoubtfulAboveAcceptable,
    /// For information, where two experts differ and both their readings are offered, the mean number of doubtful
    /// readings ranked above the lower of the two.
    DoubtfulAboveLower,
}

/// A ratio of two counts, shown multiplied by `scale`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ratio {
    pub part: f64,
    pub whole: f64,
    pub scale: f64,
}

impl Ratio {
    pub fn percent(part: u64, whole: u64) -> Ratio {
        Ratio { part: part as f64, whole: whole as f64, scale: 100.0 }
    }

    pub fn per(part: u64, whole: u64) -> Ratio {
        Ratio { part: part as f64, whole: whole as f64, scale: 1.0 }
    }

    /// A ratio whose part is an expected count, which need not be whole.
    pub fn expected(part: f64, whole: u64, scale: f64) -> Ratio {
        Ratio { part, whole: whole as f64, scale }
    }
}

impl Figure {
    /// Returns the figure's ratios for a piece, or `None` where the piece lacks the counts.
    pub fn ratios(self, piece: &PieceCounts) -> Option<Vec<Ratio>> {
        Some(match self {
            Figure::Best(layer) => {
                let offered = piece.offered?;
                shares(of_layer(&offered.best, layer), offered.frames)
            }
            Figure::Acceptable => {
                let offered = piece.offered?;
                let thin = offered.thin.as_ref()?;
                let acceptable = |layer| -> u64 {
                    let all: u64 = of_layer(&offered.best, layer)[..ACCEPTABLE].iter().sum();
                    all - of_layer(&thin.best, layer)[..ACCEPTABLE].iter().sum::<u64>()
                };
                let frames = offered.frames - thin.frames;
                LAYERS.map(|layer| Ratio::percent(acceptable(layer), frames)).to_vec()
            }
            Figure::ThinAcceptable => {
                let thin = piece.offered?.thin.as_ref()?;
                let acceptable = |layer| of_layer(&thin.best, layer)[..ACCEPTABLE].iter().sum();
                LAYERS.map(|layer| Ratio::percent(acceptable(layer), thin.frames)).to_vec()
            }
            Figure::DoubtfulPerMoment => {
                let offered = piece.offered?;
                let every = offered.every_offered()?;
                let moments = piece.layer_alternatives?.frames_with_offers()?;
                let doubtful = |layer| not_acceptable(of_layer(every, layer));
                LAYERS.map(|layer| Ratio::per(doubtful(layer), moments)).to_vec()
            }
            Figure::NothingOffered => {
                let layers = piece.layer_alternatives?;
                vec![Ratio::percent(layers.frames - layers.frames_with_offers()?, layers.frames)]
            }
            Figure::Alternatives(layer) => {
                let counts = of_layer(&piece.offered?.alternatives, layer);
                shares(counts, counts.iter().sum())
            }
            Figure::AlternativesPerMoment(layer) => {
                let offered = piece.offered?;
                let counts = of_layer(&offered.alternatives, layer);
                counts.iter().map(|&part| Ratio::per(part, offered.frames)).collect()
            }
            Figure::LayerDoubtful => {
                let layers = piece.layer_alternatives?;
                let (key, chord) = layers.every()?;
                let moments = layers.frames_with_offers()?;
                [key, chord].map(|counts| Ratio::per(not_acceptable(&counts), moments)).to_vec()
            }
            Figure::MeanOffered => {
                let offered = piece.offered?;
                vec![Ratio::per(offered.readings, offered.frames)]
            }
            Figure::BothOffered => {
                let layers = piece.layers?;
                (0..3)
                    .map(|layer| Ratio::percent(layers.offered_both[layer], layers.disagreements[layer]))
                    .collect()
            }
            Figure::SharedKept => {
                let shared = piece.shared?;
                (0..3).map(|layer| Ratio::percent(shared.kept[layer], shared.agreed[layer])).collect()
            }
            Figure::Order | Figure::OrderShare => {
                let offered = piece.offered?;
                vec![Ratio::percent(offered.misordered, offered.frames)]
            }
            Figure::RankAcceptable => {
                let order = piece.order?;
                let per_layer = |layer: &[u64; FIRST_K]| layer.map(|part| Ratio::percent(part, order.frames));
                order.rank_first.iter().flat_map(per_layer).collect()
            }
            Figure::RankReadings => {
                let order = piece.order?;
                order.rank_readings.iter().map(|&part| Ratio::per(part, order.frames)).collect()
            }
            Figure::RankDoubtfulBefore => {
                let order = piece.order?;
                (0..3)
                    .map(|layer| Ratio::per(order.rank_doubtful_before[layer], order.acceptable[layer]))
                    .collect()
            }
            Figure::EqualAcceptable => {
                let equal = piece.order?.equal.as_ref()?;
                let per_layer =
                    |layer: &[f64; FIRST_K]| layer.map(|part| Ratio::expected(part, equal.frames, 100.0));
                equal.first.iter().flat_map(per_layer).collect()
            }
            Figure::EqualReadings => {
                let equal = piece.order?.equal.as_ref()?;
                equal.readings.iter().map(|&part| Ratio::per(part, equal.frames)).collect()
            }
            Figure::FirstAcceptable => {
                let order = piece.order?;
                order
                    .first
                    .iter()
                    .flat_map(|layer| layer.iter().map(|&part| Ratio::expected(part, order.frames, 100.0)))
                    .collect()
            }
            Figure::DoubtfulBeforeAcceptable => {
                let order = piece.order?;
                let per = |layer: usize| {
                    Ratio::expected(order.doubtful_before[layer], order.acceptable[layer], 1.0)
                };
                (0..3).map(per).collect()
            }
            Figure::FirstByChance => {
                let order = piece.order?;
                let chance = order.chance_first.iter().map(|&part| Ratio::percent(part, order.frames));
                std::iter::once(Ratio::percent(order.tied_first, order.frames)).chain(chance).collect()
            }
            Figure::DoubtfulStanding => {
                let order = piece.order?;
                let all: u64 = order.standing.iter().sum();
                order.standing.iter().map(|&part| Ratio::percent(part, all)).collect()
            }
            Figure::FirstDoubtfulOnly => {
                let order = piece.order?;
                let [further_down, none] = order.first_doubtful;
                [further_down + none, further_down, none]
                    .map(|part| Ratio::percent(part, order.frames))
                    .to_vec()
            }
            Figure::DoubtfulAboveSome => {
                let order = piece.order?;
                vec![Ratio::percent(order.above_some, order.standing.iter().sum())]
            }
            Figure::AcceptableBelowSome => {
                let order = piece.order?;
                vec![Ratio::percent(order.below_some, order.acceptable_readings)]
            }
            Figure::DoubtfulAboveAcceptable => {
                let order = piece.order?;
                vec![Ratio::per(order.doubtful_above_acceptable, order.acceptable_readings)]
            }
            Figure::DoubtfulAboveLower => {
                let ranks = piece.expert_ranks?;
                vec![Ratio::per(ranks.doubtful_above, ranks.frames)]
            }
            Figure::Preferred(among) => {
                let counts = piece.preferred?;
                let hits = match among {
                    Among::Offered => &counts.offered,
                    Among::Preferred => &counts.preferred,
                };
                vec![
                    Ratio::per(hits.readings, counts.with_offers),
                    Ratio::per(hits.doubtful, counts.with_offers),
                    Ratio::percent(hits.acceptable, counts.stated),
                    Ratio::percent(hits.shared, counts.agreed),
                    Ratio::percent(hits.both_readings, counts.differing),
                    Ratio::percent(hits.both_keys, counts.differing_keys),
                ]
            }
            Figure::AtTime => {
                let practical = piece.practical?;
                shares(&by_category(&practical.at_time[STANDARD_DELAY]), practical.frames)
            }
        })
    }
}

impl Figure {
    /// Reports whether two runs are compared in this figure only over the moments where both offer something: the doubtful
    /// readings, whole and by layer.
    pub fn is_over_shared_moments(self) -> bool {
        matches!(self, Figure::DoubtfulPerMoment | Figure::LayerDoubtful)
    }

    /// Returns the figure's ratios for a piece in two runs, (after, before), over the moments where both offer
    /// something, or `None` where a run does not record what is offered at each moment, or the figure is not so
    /// compared.
    pub fn shared_ratios(self, shared: &SharedMoments) -> Option<(Vec<Ratio>, Vec<Ratio>)> {
        match self {
            Figure::DoubtfulPerMoment => Some(both_runs(shared.whole.as_ref()?)),
            Figure::LayerDoubtful => Some(both_runs(shared.layers.as_ref()?)),
            _ => None,
        }
    }
}

/// Returns the doubtful readings per moment on each layer in each run, (after, before), over the moments that both share.
fn both_runs<const N: usize>(shared: &Shared<N>) -> (Vec<Ratio>, Vec<Ratio>) {
    let of = |tallies: [Tally; N]| {
        tallies.into_iter().map(|tally| Ratio::per(tally.doubtful, shared.moments)).collect()
    };
    (of(shared.after), of(shared.before))
}

/// The columns of `Figure::Preferred`.
pub const PREFERRED_COLUMNS: [&str; 6] = [
    "readings a moment",
    "doubtful a moment",
    "an acceptable reading",
    "the experts' shared reading",
    "both experts' readings",
    "both experts' keys",
];

/// The columns of `Figure::RankReadings`.
pub const RANK_COLUMNS: [&str; FIRST_K] = ["k=1", "k=2", "k=3"];

/// The columns of `Figure::FirstAcceptable` and `Figure::RankAcceptable`, layer by layer.
pub const FIRST_K_COLUMNS: [&str; 3 * FIRST_K] = [
    "whole, k=1",
    "whole, k=2",
    "whole, k=3",
    "key, k=1",
    "key, k=2",
    "key, k=3",
    "chord, k=1",
    "chord, k=2",
    "chord, k=3",
];

/// The layers of the figures given for each: whole reading, key alone, chord alone.
pub const LAYERS: [Layer; 3] = [Layer::Whole, Layer::Key, Layer::Chord];

fn of_layer(counts: &LayerCounts, layer: Layer) -> &CategoryCounts {
    match layer {
        Layer::Whole => &counts.whole,
        Layer::Key => &counts.key,
        Layer::Chord => &counts.chord,
    }
}

fn shares(counts: &CategoryCounts, whole: u64) -> Vec<Ratio> {
    counts.iter().map(|&part| Ratio::percent(part, whole)).collect()
}
