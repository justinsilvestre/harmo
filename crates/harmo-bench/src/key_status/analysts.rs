//! Where the frames whose key is open fall against two analysts' keys:
//! where the analysts' keys differ, in the classes of disagreement that concern the key, and where they agree.
//!
//! Every pair of analyses of a piece counts, over the frames both label that have a key held at the moment.

use crate::differences::disagreement_class::{DisagreementClass, classify_disagreement};
use crate::key_status::counts::FrameTally;
use crate::runner::BenchPiece;
use harmo::offers::key_status::KeyStatus;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// Frames sorted by how two analysts' labels relate, each with those whose key is open.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AnalystKeyStatus {
    pub keys_differ: FrameTally,
    /// The frames whose labels differ as tonicization against modulation.
    pub tonicization: FrameTally,
    /// The frames whose labels name the same chord in different keys.
    pub same_chord: FrameTally,
    pub keys_agree: FrameTally,
}

impl AnalystKeyStatus {
    pub fn merge(&mut self, other: &AnalystKeyStatus) {
        self.keys_differ.merge(&other.keys_differ);
        self.tonicization.merge(&other.tonicization);
        self.same_chord.merge(&other.same_chord);
        self.keys_agree.merge(&other.keys_agree);
    }

    /// Adds a frame that two analysts label `a` and `b`.
    fn add(&mut self, (a, b): (&Label, &Label), is_open: bool) {
        if a.key == b.key {
            self.keys_agree.add(is_open);
            return;
        }
        self.keys_differ.add(is_open);
        match classify_disagreement(a, b) {
            DisagreementClass::TonicizationVsModulation => self.tonicization.add(is_open),
            DisagreementClass::DifferentKeySameChord => self.same_chord.add(is_open),
            _ => {}
        }
    }
}

/// Counts the open frames of every pair of the piece's analyses at the margin `margin`.
pub fn analyst_key_status(
    piece: &BenchPiece,
    statuses: &[Option<KeyStatus>],
    margin: f32,
) -> AnalystKeyStatus {
    let labels: Vec<&[Option<Label>]> = piece.analyses.iter().map(|(_, l)| l.as_slice()).collect();
    let mut counts = AnalystKeyStatus::default();
    for (i, j) in (0..labels.len()).flat_map(|i| (i + 1..labels.len()).map(move |j| (i, j))) {
        counts.merge(&pair_key_status((labels[i], labels[j]), statuses, margin));
    }
    counts
}

fn pair_key_status(
    (first, second): (&[Option<Label>], &[Option<Label>]),
    statuses: &[Option<KeyStatus>],
    margin: f32,
) -> AnalystKeyStatus {
    let mut counts = AnalystKeyStatus::default();
    for (frame, status) in statuses.iter().enumerate() {
        if let (Some(a), Some(b), Some(status)) = (&first[frame], &second[frame], status) {
            counts.add((a, b), status.is_open(margin));
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::engine::model::KeyHypothesisId;
    use harmo::offers::key_status::KeyRival;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;

    fn key(name: &str) -> Key {
        Key::parse(name, "major").unwrap()
    }

    fn label(key_name: &str, root: &str, tonicized: Option<&str>) -> Option<Label> {
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        Some(Label::new(key(key_name), tonicized.map(key), chord, chord.root))
    }

    fn open() -> Option<KeyStatus> {
        let rival = Some(KeyRival { hypothesis: KeyHypothesisId::new(1), gap: 0.5, reading: None });
        Some(KeyStatus { leader: KeyHypothesisId::new(0), rival, open_by_states: None })
    }

    fn counts(first: Option<Label>, second: Option<Label>) -> AnalystKeyStatus {
        pair_key_status((&[first], &[second]), &[open()], 1.0)
    }

    #[test]
    fn an_applied_chord_against_the_key_it_tonicizes_is_counted_as_tonicization() {
        let counts = counts(label("C", "D", Some("G")), label("G", "D", None));
        assert_eq!(counts.tonicization, FrameTally { frames: 1, with: 1 });
    }

    #[test]
    fn the_same_chord_in_two_keys_is_counted_as_the_same_chord() {
        let counts = counts(label("C", "F", None), label("F", "F", None));
        assert_eq!(counts.same_chord, FrameTally { frames: 1, with: 1 });
    }

    #[test]
    fn every_class_with_different_keys_is_counted_where_the_keys_differ() {
        let counts = counts(label("C", "F", None), label("F", "F", None));
        assert_eq!(counts.keys_differ.frames, 1);
    }

    #[test]
    fn labels_in_one_key_are_counted_where_the_keys_agree() {
        let counts = counts(label("C", "F", None), label("C", "G", None));
        assert_eq!(counts.keys_agree.frames, 1);
    }

    #[test]
    fn a_frame_only_one_analyst_labels_does_not_count() {
        let counts = counts(label("C", "F", None), None);
        assert_eq!(counts, AnalystKeyStatus::default());
    }
}
