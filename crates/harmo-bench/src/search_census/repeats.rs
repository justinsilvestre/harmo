//! Hypotheses held at one slice that hear the music so far as the same labels as another held hypothesis.
//! Such a hypothesis repeats a hearing that the search already holds: no label tells the two apart,
//! only where a chord is said to begin again with the same label.

use harmo::engine::layers::Layers;
use harmo::engine::model::KeyHypothesisId;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Held hypotheses that repeat another's labels, summed over slices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Repeats {
    /// Those whose segments, and each segment's label, are another's.
    pub same_segments: u64,
    /// Those whose label at every slice is another's, wherever their segments begin.
    pub same_labels: u64,
}

impl Repeats {
    pub fn sum(&mut self, other: &Repeats) {
        self.same_segments += other.same_segments;
        self.same_labels += other.same_labels;
    }
}

/// Counts, for each slice, the hypotheses in the beam, and those in the beam and beside it together,
/// that repeat another's labels, summed over slices.
pub fn count_repeats(layers: &Layers) -> (Repeats, Repeats) {
    let mut memo: HashMap<u32, Prints> = HashMap::new();
    let (mut in_beam, mut held) = (Repeats::default(), Repeats::default());
    for slice in 0..layers.key.slice_starts.len() {
        let (Some(beam), Some(beside)) = (layers.key.ranking(slice), layers.key.detail(slice)) else {
            continue;
        };
        let all = beam.iter().chain(beside.iter());
        let prints: Vec<Prints> = all.map(|id| prints_of(layers, id, &mut memo)).collect();
        in_beam.sum(&repeats_among(&prints[..beam.len()]));
        held.sum(&repeats_among(&prints));
    }
    (in_beam, held)
}

fn repeats_among(prints: &[Prints]) -> Repeats {
    let distinct = |print: fn(&Prints) -> u64| prints.iter().map(print).collect::<HashSet<u64>>().len();
    Repeats {
        same_segments: (prints.len() - distinct(|p| p.segments)) as u64,
        same_labels: (prints.len() - distinct(Prints::runs)) as u64,
    }
}

/// Fingerprints of a hypothesis's labels: of each segment with the slice where it begins, and of each run of
/// consecutive segments with one label with the slice where the run begins.
#[derive(Clone, Copy)]
struct Prints {
    segments: u64,
    /// The runs before the last one.
    earlier_runs: u64,
    last_label: Label,
    last_start: u32,
}

impl Prints {
    fn runs(&self) -> u64 {
        hash_of((self.earlier_runs, self.last_label, self.last_start))
    }
}

fn hash_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn prints_of(layers: &Layers, id: KeyHypothesisId, memo: &mut HashMap<u32, Prints>) -> Prints {
    if let Some(&prints) = memo.get(&id.0) {
        return prints;
    }
    let segment = layers.segment(id);
    let (label, start) = (segment.label(), segment.heard.start);
    let previous = layers.key.get(id).previous;
    let prints = if previous == KeyHypothesisId::NONE {
        Prints { segments: hash_of((label, start)), earlier_runs: 0, last_label: label, last_start: start }
    } else {
        let before = prints_of(layers, previous, memo);
        let segments = hash_of((before.segments, label, start));
        if before.last_label == label {
            Prints { segments, ..before }
        } else {
            Prints { segments, earlier_runs: before.runs(), last_label: label, last_start: start }
        }
    };
    memo.insert(id.0, prints);
    prints
}
