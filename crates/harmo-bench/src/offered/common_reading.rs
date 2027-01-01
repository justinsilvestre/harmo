//! Where two experts give the same label, where harmo places that label in the list it offers, beside how often a third
//! expert would be expected to give it (docs/measures.md, "A third expert").

use crate::headline::figures::Ratio;
use crate::offered::lists::{Offer, OfferedLists};
use crate::offered::order::{Untied, chosen_readings};
use crate::practical::Category;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use std::collections::HashMap;

/// A frame that two experts both label, with their label where the two are exactly the same.
pub type PairedFrame = (usize, Option<Label>);

/// Pairs each frame with the label that both experts give it, if they agree.
pub fn paired_frames<'a>(pairs: impl Iterator<Item = (usize, (&'a Label, &'a Label))>) -> Vec<PairedFrame> {
    pairs.map(|(frame, (first, second))| (frame, is_exact_match(first, second).then_some(*first))).collect()
}

/// Counts over the frames that two experts both label.
/// Those that depend on the order within a rank are expected values over every such order, all equally likely.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CommonReading {
    pub frames: u64,
    /// Frames where the two give exactly the same label. The counts below are of these frames.
    pub agreed: u64,
    /// A label offered is that label, or that label written differently.
    pub offered: u64,
    /// A label offered is exactly that label.
    pub offered_exactly: u64,
    /// That label is listed before any doubtful one.
    pub before_doubtful: f64,
    /// That label is listed first.
    pub first: f64,
}

/// The columns of `CommonReading::ratios`.
pub const COLUMNS: [&str; 5] =
    ["experts agree", "offered", "offered exactly", "before any doubtful", "ranked first"];

impl CommonReading {
    /// Counts a piece from the lists that a run saved, or returns `None` where they are malformed.
    /// Each label offered counts on its own, even where several are options of one unsettled reading,
    /// because an expert gives one label.
    pub fn of_lists(lists: &OfferedLists, untied: Untied, pairs: &[PairedFrame]) -> Option<CommonReading> {
        let each_label = OfferedLists { options: vec![], ..lists.clone() };
        let runs = chosen_readings(&each_label, untied)?;
        let run_at: HashMap<usize, usize> = runs
            .iter()
            .enumerate()
            .flat_map(|(index, (first, length, _))| (*first..first + length).map(move |f| (f, index)))
            .collect();
        let mut counts = CommonReading::default();
        for (frame, shared) in pairs {
            counts.frames += 1;
            if let Some(label) = shared {
                counts.add(run_at.get(frame).map_or(&[], |&index| runs[index].2.as_slice()), label);
            }
        }
        Some(counts)
    }

    fn add(&mut self, labels: &[(Offer, usize)], shared: &Label) {
        self.agreed += 1;
        self.offered += u64::from(labels.iter().any(|(o, _)| o.verdicts[0] <= Category::Rewritten));
        let Some((_, rank)) = labels.iter().find(|(o, _)| is_exact_match(&o.label, shared)) else { return };
        self.offered_exactly += 1;
        let is_doubtful = |offer: &Offer| !offer.verdicts[0].is_acceptable();
        if !labels.iter().any(|(o, r)| r < rank && is_doubtful(o)) {
            let level = labels.iter().filter(|(o, r)| r == rank && is_doubtful(o)).count();
            self.before_doubtful += 1.0 / (level + 1) as f64;
        }
        if labels[0].1 == *rank {
            self.first += 1.0 / labels.iter().filter(|(_, r)| r == rank).count() as f64;
        }
    }

    pub fn merge(&mut self, other: &CommonReading) {
        self.frames += other.frames;
        self.agreed += other.agreed;
        self.offered += other.offered;
        self.offered_exactly += other.offered_exactly;
        self.before_doubtful += other.before_doubtful;
        self.first += other.first;
    }

    /// The figures named by `COLUMNS`, in percent: the first of the frames that both label, the others of those where
    /// they agree.
    pub fn ratios(&self) -> Vec<Ratio> {
        let of_agreed = |part: f64| Ratio::expected(part, self.agreed, 100.0);
        vec![
            Ratio::percent(self.agreed, self.frames),
            of_agreed(self.offered as f64),
            of_agreed(self.offered_exactly as f64),
            of_agreed(self.before_doubtful),
            of_agreed(self.first),
        ]
    }
}

/// The rate, in percent, at which a third expert would be expected to give the label that two experts share,
/// where two experts agree at the rate `agreement`, in percent.
pub fn third_expert_rate(agreement: f64) -> f64 {
    100.0 * (agreement / 100.0).sqrt()
}

/// The pieces with two analyses by collection: the start of a piece's id and the collection's name.
const COLLECTIONS: [(&str, &str); 3] = [
    ("early-choral", "Bach chorales"),
    ("piano-sonatas-mozart", "Mozart piano sonatas"),
    ("variations-and-grounds", "Mozart and Beethoven variations"),
];

/// Groups pieces by collection, leaving out empty ones, and then gives all of them together.
pub fn by_collection<'a, T: Copy>(pieces: &[(&'a str, T)]) -> Vec<(&'static str, Vec<(&'a str, T)>)> {
    let of = |prefix: &str| pieces.iter().filter(|(id, _)| id.starts_with(prefix)).copied().collect();
    let groups = COLLECTIONS.iter().map(|(prefix, name)| (*name, of(prefix)));
    groups.chain([("Together", pieces.to_vec())]).filter(|(_, pieces)| !pieces.is_empty()).collect()
}
