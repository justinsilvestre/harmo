//! The key areas of the reading ranked first at the end, and whether each has footing: a chord labelled as its tonic.

use crate::differences::key::split::is_tonic_label;
use harmo::theory::label::Label;
use serde::Serialize;
use std::ops::Range;

/// Key areas with and without a tonic, and how often the key is right in each.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FootingTally {
    pub areas_without_tonic: u64,
    /// Labelled frames in areas without a tonic, and those with the expert's key.
    pub frames_without_tonic: u64,
    pub right_without_tonic: u64,
    pub areas_with_tonic: u64,
    pub frames_with_tonic: u64,
    pub right_with_tonic: u64,
}

impl FootingTally {
    pub fn merge(&mut self, other: &FootingTally) {
        self.areas_without_tonic += other.areas_without_tonic;
        self.frames_without_tonic += other.frames_without_tonic;
        self.right_without_tonic += other.right_without_tonic;
        self.areas_with_tonic += other.areas_with_tonic;
        self.frames_with_tonic += other.frames_with_tonic;
        self.right_with_tonic += other.right_with_tonic;
    }
}

/// Marks each frame that lies in a key area of the reading ranked first at the end with no chord labelled as its tonic.
pub fn areas_without_tonic(top: &[Option<Label>]) -> Vec<bool> {
    let mut marks = vec![false; top.len()];
    for area in key_areas(top) {
        if !has_tonic(&top[area.clone()]) {
            marks[area].fill(true);
        }
    }
    marks
}

pub fn tally_footing(main: &[Option<Label>], top: &[Option<Label>]) -> FootingTally {
    let mut tally = FootingTally::default();
    for area in key_areas(top) {
        let labelled = || area.clone().filter_map(|f| Some((main[f]?, top[f]?)));
        let frames = labelled().count() as u64;
        let right = labelled().filter(|(expert, engine)| expert.key == engine.key).count() as u64;
        if has_tonic(&top[area.clone()]) {
            tally.areas_with_tonic += 1;
            tally.frames_with_tonic += frames;
            tally.right_with_tonic += right;
        } else {
            tally.areas_without_tonic += 1;
            tally.frames_without_tonic += frames;
            tally.right_without_tonic += right;
        }
    }
    tally
}

fn has_tonic(labels: &[Option<Label>]) -> bool {
    labels.iter().flatten().any(is_tonic_label)
}

/// Returns the runs of consecutive frames that the reading ranked first at the end labels in one key.
pub fn key_areas(top: &[Option<Label>]) -> Vec<Range<usize>> {
    let key = |frame: usize| top[frame].map(|label| label.key);
    let mut areas = Vec::new();
    let mut start = 0;
    for frame in 1..=top.len() {
        if frame == top.len() || key(frame) != key(start) {
            if key(start).is_some() {
                areas.push(start..frame);
            }
            start = frame;
        }
    }
    areas
}
