//! Gathers the numbers that RESULTS.md states, and checks that the data still supports each sentence whose
//! wording depends on them.

use super::record::ResultsRecord;
use super::set_names::{family, row_name};
use crate::judging_point::JudgingPoint;
use crate::offered::counts::OfferedCounts;
use crate::practical::counts::{CategoryCounts, not_acceptable};
use crate::practical::{CATEGORIES, Category};
use crate::report::{AUGMENTEDNET_REFERENCE, SetRecord, exact_share};
use harmo::offers::config::SETTLED_LAG;

/// The position, among AugmentedNet's published figures, of exact match with the expert's whole label.
const WHOLE_LABEL: usize = 5;

/// The smallest unexplained share of the readings offered that "some are poor" may describe.
const SOME_POOR: f64 = 10.0;

/// The largest difference between the end of the piece and two bars after each moment, in points of the music where a
/// reading offered is acceptable, that "about as well at both" may describe.
const ABOUT_AS_WELL: f64 = 1.0;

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
    /// The share of `tune` whose notes state no chord, and how often a reading offered there and elsewhere is
    /// acceptable.
    pub thin: f64,
    pub thin_acceptable: f64,
    pub elsewhere_acceptable: f64,
    /// How often the reading ranked first at the end is exactly the expert's label, as the published systems report
    /// it, on the test pieces, and on each collection beside AugmentedNet's figure.
    pub test_exact: f64,
    pub comparison: Vec<(String, f64, Option<f64>)>,
    pub published: usize,
    pub higher_than_published: usize,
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
        let exact = |set: &SetRecord| {
            Some(exact_share(set))
                .filter(|share| share.is_finite())
                .ok_or(format!("{} has no verdicts", set.name))
        };
        let mut comparison = Vec::new();
        for set in
            family(&record.sets, "anet-test", |s| &s.name).into_iter().filter(|s| s.name != "anet-test")
        {
            let published = AUGMENTEDNET_REFERENCE.iter().find(|(name, _)| *name == set.name);
            comparison.push((
                row_name(&set.name),
                exact(set)?,
                published.map(|(_, r)| 100.0 * r[WHOLE_LABEL]),
            ));
        }
        let published: Vec<_> = comparison.iter().filter_map(|(_, e, p)| p.map(|p| (*e, p))).collect();
        let per_frame = |count: u64, frames: u64| 100.0 * count as f64 / frames.max(1) as f64;
        let test_best = category_shares(&on_test.best.whole);
        let thin =
            on_tune.thin.clone().ok_or("tune has no figures for the moments whose notes state no chord")?;
        let acceptable = |best: &CategoryCounts| best.iter().sum::<u64>() - not_acceptable(best);
        let elsewhere = acceptable(&on_tune.best.whole) - acceptable(&thin.best.whole);
        let coverage = |layer: usize| layers.coverage.get(layer).map(|c| 100.0 * c).unwrap_or(f64::NAN);
        Ok(Figures {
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
            thin: per_frame(thin.frames, on_tune.frames),
            thin_acceptable: per_frame(acceptable(&thin.best.whole), thin.frames),
            elsewhere_acceptable: per_frame(elsewhere, on_tune.frames - thin.frames),
            test_exact: exact(test)?,
            published: published.len(),
            higher_than_published: published.iter().filter(|(e, p)| e > p).count(),
            comparison,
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
                self.no_chord > self.no_key,
                "\"the chord is usually the problem, not the key\": the key fails as often as the chord",
            ),
            (
                self.rows[1][UNEXPLAINED] >= SOME_POOR,
                "\"Some of the readings it offers are poor\": few of the readings offered are unexplained",
            ),
            (
                (self.end_acceptable - self.two_bars_acceptable).abs() <= ABOUT_AS_WELL,
                "\"It does about as well at both\": it offers a good reading more often at one of the two points",
            ),
            (
                self.both_offered[2] < 50.0,
                "\"it often offers only one of their readings\": it offers both whole labels for half the music or more",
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
                self.thin_acceptable < self.elsewhere_acceptable,
                "\"harder to read\": a good reading is offered as often where the notes state no chord",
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
