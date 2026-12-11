//! Counts the frames and places where two runs differ, by group, by set of pieces and by kind of difference.

use super::Comparison;
use super::frame_effect::Group;
use super::places::Place;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Frames and places in each group, in the order of `GROUPS`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tally {
    /// The labelled frames that the counts are shares of.
    pub labelled: usize,
    pub frames: [usize; 4],
    pub places: [usize; 4],
}

/// The counts over all pieces compared, over each set of pieces, and over each kind of difference.
#[derive(Debug, Serialize)]
pub struct Summary {
    pub all: Tally,
    pub sets: Vec<(String, Tally)>,
    /// Each kind of difference over all pieces; a place whose changed readings are of several kinds counts under
    /// each of them.
    pub kinds: Vec<(String, Tally)>,
}

impl Tally {
    fn add(&mut self, place: &Place) {
        self.frames[place.group as usize] += place.length;
        self.places[place.group as usize] += 1;
    }

    /// Returns the share of the labelled frames, in percent.
    pub fn share(&self, frames: usize) -> f64 {
        100.0 * frames as f64 / self.labelled.max(1) as f64
    }
}

/// Counts the comparison, with the sets that each piece belongs to.
pub fn summarize(
    comparison: &Comparison,
    set_names: &[String],
    sets_of: &HashMap<String, Vec<String>>,
) -> Summary {
    let in_set = |id: &str, set: &str| sets_of.get(id).is_some_and(|sets| sets.iter().any(|s| s == set));
    let labelled = |set: Option<&str>| {
        let wanted = |id: &&String| set.is_none_or(|set| in_set(id, set));
        comparison.paired_frames.iter().filter(|(id, _)| wanted(id)).map(|(_, frames)| frames).sum()
    };
    let tally = |set: Option<&str>| {
        let mut tally = Tally { labelled: labelled(set), ..Tally::default() };
        let wanted = |place: &&Place| set.is_none_or(|set| in_set(&place.piece, set));
        comparison.places.iter().filter(wanted).for_each(|place| tally.add(place));
        tally
    };
    let sets = set_names.iter().map(|name| (name.clone(), tally(Some(name)))).filter(|(_, t)| t.labelled > 0);
    Summary { all: tally(None), sets: sets.collect(), kinds: by_kind(comparison) }
}

fn by_kind(comparison: &Comparison) -> Vec<(String, Tally)> {
    let labelled = comparison.paired_frames.values().sum();
    let mut kinds: BTreeMap<&str, Tally> = BTreeMap::new();
    for place in &comparison.places {
        for kind in &place.kinds {
            kinds.entry(kind).or_insert_with(|| Tally { labelled, ..Tally::default() }).add(place);
        }
    }
    let mut kinds: Vec<(String, Tally)> = kinds.into_iter().map(|(kind, t)| (kind.to_string(), t)).collect();
    kinds.sort_by_key(|(_, tally)| std::cmp::Reverse(tally.frames.iter().sum::<usize>()));
    kinds
}

/// The places of a group, largest first.
pub fn places_of(comparison: &Comparison, group: Group) -> Vec<&Place> {
    let mut places: Vec<&Place> = comparison.places.iter().filter(|place| place.group == group).collect();
    places
        .sort_by(|a, b| b.length.cmp(&a.length).then_with(|| (&a.piece, a.first).cmp(&(&b.piece, b.first))));
    places
}
