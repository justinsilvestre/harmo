//! Gathers the numbers that RESULTS.md states, and checks that the data still supports each sentence whose
//! wording depends on them.

use super::closure::CollectionClosure;
use super::record::ResultsRecord;
use super::set_names::row_name;
use crate::bootstrap::ratio::values;
use crate::judging_point::JudgingPoint;
use crate::offered::common_reading::third_expert_rate;
use crate::offered::counts::OfferedCounts;
use crate::practical::counts::{CategoryCounts, not_acceptable};
use crate::practical::{CATEGORIES, Category};
use crate::report::SetRecord;
use crate::report::published::Row;
use harmo::offers::config::SETTLED_LAG;

/// The positions, among AugmentedNet's published figures, of exact match with the expert's key alone and with the
/// whole label.
const KEY: usize = 0;
const WHOLE_LABEL: usize = 5;

/// How often the first reading listed is exactly the whole expert label on the six collections AugmentedNet reports,
/// counted as it counts them, in percent, on the labels as published rather than as corrected here. It comes from a
/// separate run made on this date, because the bench no longer holds the published labels
/// (`tools/prepare_corpus.py --data DIR --no-corrections` writes them).
pub const PUBLISHED_LABELS_FIGURE: f64 = 50.1;
/// The same figure on the corrected labels in that run. Its difference from the one above is how far the label
/// corrections alone move the figure, and harmo is called ahead only where it leads by more than that. Once the figure
/// on the corrected labels has moved from it by as much, make the run again.
const CORRECTED_LABELS_FIGURE: f64 = 52.6;
pub const PUBLISHED_LABELS_DATE: &str = "1 January 2027";

/// The smallest unexplained share of the readings offered that "some are doubtful" may describe.
const SOME_DOUBTFUL: f64 = 10.0;

/// The largest difference between the end of the piece and two bars after each moment, in points of the music where a
/// reading offered is acceptable, that "about as well at both" may describe.
const ABOUT_AS_WELL: f64 = 1.0;

/// How far from half of the music, in points, "about half" may be.
const ABOUT_HALF: f64 = 10.0;

const UNEXPLAINED: usize = Category::Unexplained as usize;

/// Every number RESULTS.md states, as percentages, and those that its wording rests on.
#[derive(Clone, Debug, PartialEq)]
pub struct Figures {
    /// The five groups on `tune` of the best of the readings offered at the end of the piece, of every reading
    /// offered then, each counted on its own, and of the best of the readings offered two bars after each moment.
    pub rows: [[f64; CATEGORIES.len()]; 3],
    /// The readings offered of each moment on `tune`, on average: at the end of the piece, and two bars after it.
    pub end_offered: f64,
    pub two_bars_offered: f64,
    /// The music on `tune` for which one of the readings offered is acceptable, at the same two points.
    pub end_acceptable: f64,
    pub two_bars_acceptable: f64,
    /// Of the doubtful readings offered at the end of the piece on `tune`, the share ranked above every acceptable
    /// reading at their moment, level with the first, below it, and at moments with none.
    pub standing: [f64; 4],
    /// The music on `tune` where the first rank holds only doubtful readings, at the end of the piece: where an
    /// acceptable reading is offered further down, and where none is.
    pub first_doubtful: [f64; 2],
    /// On `tune` at the end of the piece, the share of the doubtful readings ranked above at least one acceptable
    /// reading, and of the acceptable readings ranked below at least one doubtful one.
    pub above_some: f64,
    pub below_some: f64,
    pub tune_pieces: usize,
    pub test_pieces: usize,
    /// The best of the readings offered at the end of the piece, on the test pieces: right and unexplained.
    pub test_right: f64,
    pub test_unexplained: f64,
    /// The music on `tune` where no reading offered at the end of the piece has an acceptable key, and where none
    /// has an acceptable chord.
    pub no_key: f64,
    pub no_chord: f64,
    /// On the pieces with two analyses, where the experts differ, how often both their readings are
    /// offered: the key, the chord, and the whole label.
    pub agreement_pieces: usize,
    pub both_offered: [f64; 3],
    /// Where two experts give the same label, how often a reading offered at the end of the piece is right or
    /// written differently: on `tune`, and on `agreement-tune`, the same pieces without TAVERN.
    pub shared: [f64; 2],
    /// The pieces of `tune` with two analyses, by collection and together: how often the experts agree, how often a
    /// third expert would be expected to give their shared label, and, where they agree, how often it is offered, offered
    /// exactly as they write it, ranked before any doubtful reading and ranked first.
    pub third_expert: Vec<(&'static str, [f64; 6])>,
    /// The share of `tune` whose notes state no chord, and how often a reading offered there and elsewhere is
    /// acceptable.
    pub thin: f64,
    pub thin_acceptable: f64,
    pub elsewhere_acceptable: f64,
    /// How often the reading listed first at the end is exactly the expert's label, as AugmentedNet reports it, on
    /// all the test pieces.
    pub test_exact: f64,
    /// For each collection of the test pieces, how often it is exactly the expert's whole label and key alone,
    /// beside AugmentedNet's figures where it has them.
    pub collections: Vec<Collection>,
    /// The same for the six collections AugmentedNet reports, counted as it counts them.
    pub six: Collection,
    /// The cadences, phrase endings and key changes offered at the end of the piece, against the experts' labels, by
    /// collection: of `tune`, and of the test pieces.
    pub closure: [Vec<CollectionClosure>; 2],
    /// The figures of all the readings offered at the end of the piece and of those preferred, on `tune`
    /// (`PreferredCounts::shares`).
    pub preferred: [[f64; 6]; 2],
}

/// How often one system gives exactly the expert's whole label, and exactly the expert's key, for a group of pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    pub name: String,
    pub harmo: [f64; 2],
    pub augmentednet: Option<[f64; 2]>,
}

impl Collection {
    fn of(name: String, row: &Row) -> Result<Collection, String> {
        let frames = row.counts.frames as f64;
        if frames == 0.0 {
            return Err(format!("{} has no labelled moments", row.name));
        }
        let harmo = [100.0 * row.counts.first[0] / frames, 100.0 * row.counts.first[1] / frames];
        let augmentednet = row.published.map(|p| [100.0 * p[WHOLE_LABEL], 100.0 * p[KEY]]);
        Ok(Collection { name, harmo, augmentednet })
    }
}

/// Formats a percentage as a whole number.
pub fn whole(percent: f64) -> String {
    format!("{percent:.0}")
}

fn mean_offered(counts: &OfferedCounts) -> f64 {
    counts.readings as f64 / counts.frames.max(1) as f64
}

fn category_shares(counts: &CategoryCounts) -> [f64; CATEGORIES.len()] {
    let total: u64 = counts.iter().sum();
    counts.map(|count| 100.0 * count as f64 / total.max(1) as f64)
}

impl Figures {
    /// Gathers the figures from a run, or says which one is missing.
    pub fn gather(record: &ResultsRecord) -> Result<Figures, String> {
        let find = |name: &str| {
            record.sets.iter().find(|s| s.name == name).ok_or(format!("RESULTS.md needs the set {name}"))
        };
        let judged = |set: &SetRecord, point: JudgingPoint| {
            let offers = set.judged.at(point).clone();
            offers.ok_or(format!("{} has no readings offered {}", set.name, point.text(SETTLED_LAG)))
        };
        let (tune, test, agreement) = (find("tune")?, find("anet-test")?, find("agreement")?);
        let shared = |set: &SetRecord| {
            let shared = set.judged.at_end.as_ref().and_then(|judged| judged.shared.as_ref());
            shared.map(|s| 100.0 * s.kept[0] as f64 / s.agreed[0].max(1) as f64).unwrap_or(f64::NAN)
        };
        let (on_tune, on_test) =
            (judged(tune, JudgingPoint::End)?.counts, judged(test, JudgingPoint::End)?.counts);
        let two_bars = judged(tune, JudgingPoint::TwoBars)?.counts;
        let layers = judged(agreement, JudgingPoint::End)?
            .layers
            .ok_or("agreement has no figures for both experts' readings offered")?;
        let compared =
            record.comparison.as_ref().ok_or("RESULTS.md needs the comparison with AugmentedNet")?;
        let named = |row: &Row| Collection::of(row_name(&row.name), row);
        let mut collections = Vec::new();
        for row in &compared.collections {
            let counted =
                if row.name == compared.variations_both.name { &compared.variations_both } else { row };
            collections.push(named(counted)?);
        }
        collections.push(named(&compared.sonatas)?);
        let six = Collection::of("The six collections AugmentedNet reports".into(), &compared.six)?;
        let per_frame = |count: u64, frames: u64| 100.0 * count as f64 / frames.max(1) as f64;
        let test_best = category_shares(&on_test.best.whole);
        let thin =
            on_tune.thin.clone().ok_or("tune has no figures for the moments whose notes state no chord")?;
        let acceptable = |best: &CategoryCounts| best.iter().sum::<u64>() - not_acceptable(best);
        let elsewhere = acceptable(&on_tune.best.whole) - acceptable(&thin.best.whole);
        let coverage = |layer: usize| layers.coverage.get(layer).map(|c| 100.0 * c).unwrap_or(f64::NAN);
        let order = record.order.as_ref().ok_or("RESULTS.md needs the order figures of tune")?;
        let preferred =
            record.preferred.as_ref().ok_or("RESULTS.md needs the figures of the readings preferred")?;
        let standing_total = order.standing.iter().sum::<u64>();
        Ok(Figures {
            above_some: per_frame(order.above_some, standing_total),
            below_some: per_frame(order.below_some, order.acceptable_readings),
            standing: order.standing.map(|part| per_frame(part, standing_total)),
            first_doubtful: order.first_doubtful.map(|part| per_frame(part, order.frames)),
            rows: [
                category_shares(&on_tune.best.whole),
                category_shares(&on_tune.every.whole),
                category_shares(&two_bars.best.whole),
            ],
            end_offered: mean_offered(&on_tune),
            two_bars_offered: mean_offered(&two_bars),
            end_acceptable: per_frame(acceptable(&on_tune.best.whole), on_tune.frames),
            two_bars_acceptable: per_frame(acceptable(&two_bars.best.whole), two_bars.frames),
            tune_pieces: tune.pieces,
            test_pieces: test.pieces,
            test_right: test_best[0],
            test_unexplained: test_best[UNEXPLAINED],
            no_key: per_frame(not_acceptable(&on_tune.best.key), on_tune.frames),
            no_chord: per_frame(not_acceptable(&on_tune.best.chord), on_tune.frames),
            agreement_pieces: agreement.pieces,
            both_offered: [coverage(0), coverage(1), coverage(2)],
            shared: [shared(tune), shared(find("agreement-tune")?)],
            third_expert: record
                .common_reading
                .iter()
                .map(|(name, counts)| {
                    let figures = values(&[counts.ratios()]);
                    let [agreement, offered, exactly, before_doubtful, first] = figures[..] else {
                        return Err("RESULTS.md needs five figures on the experts' shared label".to_string());
                    };
                    let rate = third_expert_rate(agreement);
                    Ok((*name, [agreement, rate, offered, exactly, before_doubtful, first]))
                })
                .collect::<Result<_, _>>()?,
            thin: per_frame(thin.frames, on_tune.frames),
            thin_acceptable: per_frame(acceptable(&thin.best.whole), thin.frames),
            elsewhere_acceptable: per_frame(elsewhere, on_tune.frames - thin.frames),
            test_exact: Collection::of("all".into(), &compared.all_test)?.harmo[0],
            collections,
            six,
            closure: record.closure.clone(),
            preferred: [&preferred.offered, &preferred.preferred].map(|hits| preferred.shares(hits)),
        })
    }

    /// Gives the music with no acceptable chord offered, to one decimal place.
    pub fn no_chord_text(&self) -> String {
        format!("{:.1}", self.no_chord)
    }

    /// Gives the music with no acceptable key offered, to one decimal place.
    pub fn no_key_text(&self) -> String {
        format!("{:.1}", self.no_key)
    }

    /// Checks every sentence of RESULTS.md whose wording depends on the figures, and names those the figures
    /// no longer support.
    pub fn check(&self) -> Result<(), String> {
        let claims = [
            (
                self.closure[0].iter().any(|row| row.columns().iter().any(|t| t.labels > 0.0)),
                "the table of cadences, phrase endings and key changes: no collection has labels",
            ),
            (
                self.preferred.iter().flatten().all(|figure| figure.is_finite()),
                "the table of the readings preferred: figures are missing",
            ),
            (
                self.preferred[1][1] * 2.0 < self.preferred[1][0],
                "\"most of them acceptable\": half of the readings preferred or more are doubtful",
            ),
            (
                self.no_chord > self.no_key,
                "\"the chord is usually the problem, not the key\": the key fails as often as the chord",
            ),
            (
                self.rows[1][UNEXPLAINED] >= SOME_DOUBTFUL,
                "\"Some of the readings it offers are doubtful\": few of the readings offered are unexplained",
            ),
            (
                (self.end_acceptable - self.two_bars_acceptable).abs() <= ABOUT_AS_WELL,
                "\"It does about as well at both\": it offers a good reading more often at one of the two points",
            ),
            (
                (self.both_offered[2] - 50.0).abs() <= ABOUT_HALF,
                "\"both their readings for only about half\": it offers both whole labels for far more or far less of the music",
            ),
            (
                self.both_offered.iter().all(|c| c.is_finite()),
                "\"both experts' readings\": the figures are missing",
            ),
            (
                self.shared.iter().all(|s| s.is_finite()),
                "\"Where two experts agree\": the figures are missing",
            ),
            (
                !self.third_expert.is_empty()
                    && self.third_expert.iter().all(|(_, figures)| figures.iter().all(|f| f.is_finite())),
                "the table of the third expert: figures are missing",
            ),
            (
                self.thin_acceptable < self.elsewhere_acceptable,
                "\"harder to read\": a good reading is offered as often where the notes state no chord",
            ),
            (
                self.six.augmentednet.is_some_and(|a| a[1] > self.six.harmo[1]),
                "\"AugmentedNet is ahead on the key alone\": harmo is as good on the key",
            ),
            (
                self.six.harmo[0] > PUBLISHED_LABELS_FIGURE,
                "\"some of the experts' labels are corrected here\": the corrections no longer raise the figure",
            ),
            (
                self.six.augmentednet.is_some_and(|a| {
                    PUBLISHED_LABELS_FIGURE - a[0] > CORRECTED_LABELS_FIGURE - PUBLISHED_LABELS_FIGURE
                }),
                "\"still ahead of AugmentedNet\": on the published labels it leads by no more than the corrections add",
            ),
            (
                (self.six.harmo[0] - CORRECTED_LABELS_FIGURE).abs()
                    <= CORRECTED_LABELS_FIGURE - PUBLISHED_LABELS_FIGURE,
                "\"on the labels as published\": the fixed run is out of date, so make it again",
            ),
        ];
        let failed: Vec<&str> = claims.iter().filter(|(holds, _)| !holds).map(|(_, why)| *why).collect();
        if failed.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "RESULTS.md would state what the figures no longer support:\n- {}",
                failed.join("\n- ")
            ))
        }
    }
}
