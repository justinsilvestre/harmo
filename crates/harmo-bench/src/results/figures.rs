//! Gathers the numbers that RESULTS.md states, and checks that the data still supports each sentence whose
//! wording depends on them.

use super::record::ResultsRecord;
use super::set_names::{family, row_name};
use crate::practical::counts::{CategoryCounts, KindCounts, by_category, not_acceptable};
use crate::practical::{CATEGORIES, Category};
use crate::report::practical::mean_offered;
use crate::report::{AUGMENTEDNET_REFERENCE, SetRecord, exact_share};

/// The position, among AugmentedNet's published figures, of exact match with the expert's whole label.
const WHOLE_LABEL: usize = 5;

/// The smallest unexplained share of the readings offered that "some are poor" may describe.
const SOME_POOR: f64 = 10.0;

const UNEXPLAINED: usize = Category::Unexplained as usize;

/// Every number RESULTS.md states, as percentages, and those that its wording rests on.
#[derive(Clone, Debug, PartialEq)]
pub struct Figures {
    /// The five groups on `tune` of the best of the readings offered two quarter notes after each moment,
    /// of the best of those still offered two bars after it, and of every reading still offered two bars
    /// after it, each counted on its own.
    pub rows: [[f64; CATEGORIES.len()]; 3],
    /// The readings offered of each moment on `tune`, on average: two quarter notes after it, and two bars
    /// after it.
    pub early_offered: f64,
    pub settled_offered: f64,
    pub tune_pieces: usize,
    pub test_pieces: usize,
    /// The best of the readings still offered two bars on, on the test pieces: right and unexplained.
    pub test_right: f64,
    pub test_unexplained: f64,
    /// The music on `tune` where no reading still offered two bars on has an acceptable key, and where none
    /// has an acceptable chord.
    pub no_key: f64,
    pub no_chord: f64,
    /// On the pieces with two analyses, where the experts differ, how often both their readings are
    /// offered: the key, the chord, and the whole label.
    pub agreement_pieces: usize,
    pub both_offered: [f64; 3],
    /// Where two experts give the same label, how often a reading still offered two bars on is right or written
    /// differently: on `tune`, and on `agreement-tune`, the same pieces without TAVERN.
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

fn shares(kinds: &KindCounts, frames: u64) -> [f64; CATEGORIES.len()] {
    by_category(kinds).map(|count| 100.0 * count as f64 / frames.max(1) as f64)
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
        let settled = |set: &SetRecord| {
            set.offered.clone().ok_or(format!("{} has no readings offered two bars on", set.name))
        };
        let (tune, test, agreement) = (find("tune")?, find("anet-test")?, find("agreement")?);
        let shared = |set: &SetRecord| {
            let shared = set.agreement.as_ref().and_then(|a| a.shared.as_ref());
            shared.map(|s| 100.0 * s.kept[0] as f64 / s.agreed[0].max(1) as f64).unwrap_or(f64::NAN)
        };
        let on_tune = tune.practical.clone().ok_or("tune has no practical verdicts")?;
        let (tune_settled, test_settled) = (settled(tune)?, settled(test)?);
        let layers = agreement
            .agreement
            .as_ref()
            .and_then(|a| a.layers.as_ref())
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
        let test_best = category_shares(&test_settled.best.whole);
        let thin = tune_settled
            .thin
            .clone()
            .ok_or("tune has no figures for the moments whose notes state no chord")?;
        let acceptable = |best: &CategoryCounts| best.iter().sum::<u64>() - not_acceptable(best);
        let elsewhere = acceptable(&tune_settled.best.whole) - acceptable(&thin.best.whole);
        let coverage = |layer: usize| layers.coverage.get(layer).map(|c| 100.0 * c).unwrap_or(f64::NAN);
        Ok(Figures {
            rows: [
                shares(&on_tune.offered_best, on_tune.frames),
                category_shares(&tune_settled.best.whole),
                category_shares(&tune_settled.every.whole),
            ],
            early_offered: mean_offered(&on_tune),
            settled_offered: tune_settled.readings as f64 / tune_settled.frames.max(1) as f64,
            tune_pieces: tune.pieces,
            test_pieces: test.pieces,
            test_right: test_best[0],
            test_unexplained: test_best[UNEXPLAINED],
            no_key: per_frame(not_acceptable(&tune_settled.best.key), tune_settled.frames),
            no_chord: per_frame(not_acceptable(&tune_settled.best.chord), tune_settled.frames),
            agreement_pieces: agreement.pieces,
            both_offered: [coverage(0), coverage(1), coverage(2)],
            shared: [shared(tune), shared(find("agreement-tune")?)],
            thin: per_frame(thin.frames, tune_settled.frames),
            thin_acceptable: per_frame(acceptable(&thin.best.whole), thin.frames),
            elsewhere_acceptable: per_frame(elsewhere, tune_settled.frames - thin.frames),
            test_exact: exact(test)?,
            published: published.len(),
            higher_than_published: published.iter().filter(|(e, p)| e > p).count(),
            comparison,
        })
    }

    /// Names the number of readings offered two quarter notes on, on average, as the text gives it.
    pub fn early_offered_word(&self) -> &'static str {
        match self.early_offered.round() as u32 {
            2 => "two",
            3 => "three",
            _ => "four",
        }
    }

    /// Gives the music with no acceptable chord offered two bars on, to one decimal place.
    pub fn no_chord_text(&self) -> String {
        format!("{:.1}", self.no_chord)
    }

    /// Gives the music with no acceptable key offered two bars on, to one decimal place.
    pub fn no_key_text(&self) -> String {
        format!("{:.1}", self.no_key)
    }

    /// Gives the number of readings still offered two bars on, on average, to one decimal place.
    pub fn settled_offered_text(&self) -> String {
        format!("{:.1}", self.settled_offered)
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
                self.rows[2][UNEXPLAINED] >= SOME_POOR,
                "\"Some of the readings it offers are poor\": few of the readings offered are unexplained",
            ),
            (
                (2.0..4.5).contains(&self.early_offered),
                "\"about N readings of a moment\": the mean offered is not near two, three or four",
            ),
            (
                self.settled_offered < self.early_offered - 0.5,
                "\"It drops most of its readings within two bars\": it keeps about as many as it offered",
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
            (
                self.published > 0,
                "\"higher than AugmentedNet on N of the M collections\": no published figures",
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
