//! Chord accuracy split by whether the key is right, to show how much chord errors depend on key errors.

use harmo::theory::label::Label;
use harmo::theory::label::matching::feature_matches;
use serde::Serialize;

/// Indices into the benchmark's feature flags: key, then quality, inversion, root and chord.
const KEY: usize = 0;
const CHORD_LAYER: [usize; 4] = [2, 3, 4, 6];

/// Frames and how many of them match on quality, inversion, root and chord.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct ChordLayerCounts {
    pub frames: u64,
    pub quality: u64,
    pub inversion: u64,
    pub root: u64,
    pub chord: u64,
}

impl ChordLayerCounts {
    fn add(&mut self, flags: [bool; 4]) {
        self.frames += 1;
        self.quality += flags[0] as u64;
        self.inversion += flags[1] as u64;
        self.root += flags[2] as u64;
        self.chord += flags[3] as u64;
    }

    fn merge(&mut self, other: &ChordLayerCounts) {
        self.frames += other.frames;
        self.quality += other.quality;
        self.inversion += other.inversion;
        self.root += other.root;
        self.chord += other.chord;
    }
}

/// The first-ranked reading's chord-layer matches against the main analysis, on frames with the key right and wrong.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct KeyDependence {
    pub key_right: ChordLayerCounts,
    pub key_wrong: ChordLayerCounts,
}

impl KeyDependence {
    pub fn merge(&mut self, other: &KeyDependence) {
        self.key_right.merge(&other.key_right);
        self.key_wrong.merge(&other.key_wrong);
    }

    /// Returns the share of frames with the chord wrong whose key is right, as a fraction.
    pub fn chord_wrong_key_right_share(&self) -> f64 {
        let right = self.key_right.frames - self.key_right.chord;
        let wrong = right + self.key_wrong.frames - self.key_wrong.chord;
        if wrong == 0 { 0.0 } else { right as f64 / wrong as f64 }
    }
}

/// Counts the frames that both the expert and the engine label.
pub fn tally_key_dependence(expert: &[Option<Label>], engine: &[Option<Label>]) -> KeyDependence {
    let mut tally = KeyDependence::default();
    for (expert, engine) in expert.iter().zip(engine) {
        let (Some(expert), Some(engine)) = (expert, engine) else {
            continue;
        };
        let flags = feature_matches(engine, expert);
        let side = if flags[KEY] { &mut tally.key_right } else { &mut tally.key_wrong };
        side.add(CHORD_LAYER.map(|i| flags[i]));
    }
    tally
}
