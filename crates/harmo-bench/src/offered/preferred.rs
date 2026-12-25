//! How the readings preferred (`harmo::offers::preferred`) compare with all those offered, by the same figures for both.

use crate::offered::lists::{ListRun, Offer, OfferedLists};
use crate::offered::readings::saved_options;
use crate::practical::Category;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The counts of a piece over its labelled frames, for all the readings offered and for those preferred.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PreferredCounts {
    /// The frames at which something is offered, and those whose notes state a chord.
    pub with_offers: u64,
    pub stated: u64,
    /// The frames, once for each pair of experts, at which the two give the same reading, different readings, and different
    /// keys.
    pub agreed: u64,
    pub differing: u64,
    pub differing_keys: u64,
    pub offered: Hits,
    pub preferred: Hits,
}

/// What a list of readings holds, summed over the frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hits {
    /// The readings, the options of one unsettled reading counted once.
    pub readings: u64,
    /// Those that are not acceptable.
    pub doubtful: u64,
    /// The frames whose notes state a chord at which one of them is acceptable.
    pub acceptable: u64,
    /// The frames at which one of them is the reading that two experts share, right or written differently.
    pub shared: u64,
    /// The frames at which they include both experts' differing readings, and both their differing keys.
    pub both_readings: u64,
    pub both_keys: u64,
}

impl PreferredCounts {
    /// Counts the lists that a run saved, given the frames whose notes state no chord and each frame that two experts label with
    /// their labels. Returns `None` where the lists are malformed or say nothing of what is preferred.
    pub fn of_lists<'a>(
        lists: &OfferedLists,
        thin: &[bool],
        pairs: impl Iterator<Item = (usize, (&'a Label, &'a Label))>,
    ) -> Option<PreferredCounts> {
        let runs = moments(lists)?;
        let mut counts = PreferredCounts::default();
        let mut run_at: HashMap<usize, usize> = HashMap::new();
        for (index, moment) in runs.iter().enumerate() {
            let frames = moment.run.first..moment.run.first + moment.run.length;
            let stated = frames.clone().filter(|&f| !thin.get(f).copied().unwrap_or(false)).count() as u64;
            counts.add_moment(moment, stated);
            run_at.extend(frames.map(|frame| (frame, index)));
        }
        for (frame, experts) in pairs {
            if let Some(&index) = run_at.get(&frame) {
                counts.add_experts(&runs[index], experts);
            }
        }
        Some(counts)
    }

    /// The figures of all the readings offered, or of those preferred: readings and doubtful readings a moment, then the shares,
    /// in percent, of the music with an acceptable reading, the experts' shared reading, both their readings and both their keys.
    pub fn shares(&self, hits: &Hits) -> [f64; 6] {
        let per = |part: u64, whole: u64| part as f64 / whole as f64;
        [
            per(hits.readings, self.with_offers),
            per(hits.doubtful, self.with_offers),
            100.0 * per(hits.acceptable, self.stated),
            100.0 * per(hits.shared, self.agreed),
            100.0 * per(hits.both_readings, self.differing),
            100.0 * per(hits.both_keys, self.differing_keys),
        ]
    }

    fn add_moment(&mut self, moment: &Moment, stated: u64) {
        let frames = moment.run.length as u64;
        self.stated += stated;
        self.with_offers += if moment.run.offers.is_empty() { 0 } else { frames };
        for (hits, only_preferred) in [(&mut self.offered, false), (&mut self.preferred, true)] {
            let readings = moment.readings(only_preferred);
            let doubtful = readings.iter().filter(|verdict| !verdict.is_acceptable()).count();
            hits.readings += frames * readings.len() as u64;
            hits.doubtful += frames * doubtful as u64;
            hits.acceptable += if doubtful < readings.len() { stated } else { 0 };
        }
    }

    fn add_experts(&mut self, moment: &Moment, (first, second): (&Label, &Label)) {
        let is_shared = is_exact_match(first, second);
        let keys_differ = first.key != second.key;
        self.agreed += u64::from(is_shared);
        self.differing += u64::from(!is_shared);
        self.differing_keys += u64::from(keys_differ);
        for (hits, only) in [(&mut self.offered, false), (&mut self.preferred, true)] {
            let has_reading = |expert: &Label| moment.has(only, |offer| is_exact_match(&offer.label, expert));
            let has_key = |expert: &Label| moment.has(only, |offer| offer.label.key == expert.key);
            let is_kept = |offer: &Offer| offer.verdicts[0] <= Category::Rewritten;
            hits.shared += u64::from(is_shared && moment.has(only, is_kept));
            hits.both_readings += u64::from(!is_shared && has_reading(first) && has_reading(second));
            hits.both_keys += u64::from(keys_differ && has_key(first) && has_key(second));
        }
    }

    pub fn merge(&mut self, other: &PreferredCounts) {
        self.with_offers += other.with_offers;
        self.stated += other.stated;
        self.agreed += other.agreed;
        self.differing += other.differing;
        self.differing_keys += other.differing_keys;
        self.offered.merge(&other.offered);
        self.preferred.merge(&other.preferred);
    }
}

impl Hits {
    fn merge(&mut self, other: &Hits) {
        self.readings += other.readings;
        self.doubtful += other.doubtful;
        self.acceptable += other.acceptable;
        self.shared += other.shared;
        self.both_readings += other.both_readings;
        self.both_keys += other.both_keys;
    }
}

/// A run of frames with, for each offer, the reading it is an option of and whether it is preferred.
struct Moment {
    run: ListRun,
    numbers: Option<Vec<usize>>,
    preferred: Vec<bool>,
}

fn moments(lists: &OfferedLists) -> Option<Vec<Moment>> {
    let preferred = lists.preferred_offers()?;
    let runs = lists.decode().ok()?.into_iter().zip(lists.reading_numbers().ok()?).zip(preferred);
    let moment = |((run, numbers), preferred): ((ListRun, _), Vec<bool>)| {
        (run.offers.len() == preferred.len()).then_some(Moment { run, numbers, preferred })
    };
    runs.map(moment).collect()
}

impl Moment {
    /// The verdict on each reading, that of its best option; only on the readings with an option preferred, where asked.
    fn readings(&self, only_preferred: bool) -> Vec<Category> {
        let number = |offer: usize| self.numbers.as_ref().map_or(offer, |numbers| numbers[offer]);
        let is_preferred = |best: usize| {
            (0..self.preferred.len()).any(|offer| self.preferred[offer] && number(offer) == number(best))
        };
        let options = saved_options(&self.run.offers, self.numbers.as_deref()).into_iter();
        let kept = options.filter(|&best| !only_preferred || is_preferred(best));
        kept.map(|best| self.run.offers[best].verdicts[0]).collect()
    }

    fn has(&self, only_preferred: bool, test: impl Fn(&Offer) -> bool) -> bool {
        self.run.offers.iter().zip(&self.preferred).any(|(offer, &is)| (is || !only_preferred) && test(offer))
    }
}
