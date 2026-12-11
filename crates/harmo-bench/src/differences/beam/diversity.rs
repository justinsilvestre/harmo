//! Measures how varied the beam is, to show whether near-duplicate hypotheses crowd it.

use harmo::engine::model::KeySegment;
use harmo::engine::search::Analysis;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::HashSet;
use std::hash::Hash;

/// Sums over slices of how varied the beam is.
#[derive(Clone, Debug, Default, Serialize)]
pub struct BeamTally {
    pub slices: u64,
    /// Distinct full readings (key, numeral, quality, inversion) held at the slice.
    pub readings: u64,
    /// Distinct pairs of chord and key held at the slice.
    pub chord_keys: u64,
    /// Distinct keys held at the slice.
    pub keys: u64,
    /// Distinct chords (root, quality and inversion) held at the slice, whatever their key.
    pub chords: u64,
    /// Chord hypotheses kept after the slice: the chord layer's ranking there.
    pub chord_hypotheses: u64,
}

impl BeamTally {
    pub fn merge(&mut self, other: &BeamTally) {
        self.slices += other.slices;
        self.readings += other.readings;
        self.chord_keys += other.chord_keys;
        self.keys += other.keys;
        self.chords += other.chords;
        self.chord_hypotheses += other.chord_hypotheses;
    }

    /// Adds one slice, given the last segment of each hypothesis in the beam after it
    /// and how many chord hypotheses were kept.
    fn add_slice(&mut self, segments: &[KeySegment], chord_hypotheses: usize) {
        let labels: Vec<Label> = segments.iter().map(KeySegment::label).collect();
        self.slices += 1;
        self.readings += distinct(labels.iter().copied());
        self.chord_keys += distinct(segments.iter().map(|s| (s.heard.chord, s.function.key)));
        self.keys += distinct(labels.iter().map(|l| l.key));
        self.chords += distinct(labels.iter().map(|l| (l.root, l.quality, l.inversion)));
        self.chord_hypotheses += chord_hypotheses as u64;
    }
}

/// Counts, at every slice, the distinct readings, keys and chords that the beam gives its last segments,
/// and the chord hypotheses kept.
pub fn tally_beam(analysis: &Analysis) -> BeamTally {
    let mut tally = BeamTally::default();
    let chord_rankings = analysis.layers.chord.rankings();
    for (beam, chord_ranking) in analysis.layers.key.rankings().zip(chord_rankings) {
        let segments: Vec<KeySegment> =
            beam.iter().map(|hypothesis| analysis.layers.segment(hypothesis)).collect();
        tally.add_slice(&segments, chord_ranking.len());
    }
    tally
}

fn distinct<T: Eq + Hash>(values: impl Iterator<Item = T>) -> u64 {
    values.collect::<HashSet<T>>().len() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::engine::model::{Function, Reading};
    use harmo::engine::test_layers::key_segment;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;

    fn segment(key: &str, root: &str) -> KeySegment {
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        key_segment(Reading { chord, function: Function::diatonic(Key::parse(key, "major").unwrap()) })
    }

    /// One slice whose beam reads G major as V in C, as I in G, and C major as I in C, with two chord hypotheses.
    fn tally() -> BeamTally {
        let mut tally = BeamTally::default();
        tally.add_slice(&[segment("C", "G"), segment("G", "G"), segment("C", "C")], 2);
        tally
    }

    #[test]
    fn counts_distinct_keys() {
        assert_eq!(tally().keys, 2);
    }

    #[test]
    fn counts_distinct_chords_whatever_their_key() {
        assert_eq!(tally().chords, 2);
    }

    #[test]
    fn counts_the_chord_hypotheses_kept() {
        assert_eq!(tally().chord_hypotheses, 2);
    }
}
