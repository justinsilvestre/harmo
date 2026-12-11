//! How often the key and the chord change, for the main analyst,
//! for the readings held at the moment and for the reading ranked first at the end traced back from the end.
//!
//! Only frames that the main analyst labels count, and a change is counted
//! between two consecutive such frames that both have a value and differ.
//! A chord is its root, quality and inversion, whatever the key.

pub mod kinds;

use super::committed_key_counts::KeyAtTime;
use super::key_status::counts::settled_key_changes;
use super::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use harmo::engine::history::chord_reading_at;
use harmo::engine::search::Analysis;
use harmo::heard::lagged_slice;
use harmo::offers::key_status::KeyStatus;
use harmo::offers::layer::ChordName;
use harmo::theory::label::Label;
use kinds::{NowKeyChanges, now_key_changes};
use serde::{Deserialize, Serialize};

/// Key and chord changes of one source.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Changes {
    pub key: u64,
    pub chord: u64,
}

/// The bars of some pieces and the changes in each source over them.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stability {
    pub bars: u64,
    pub expert: Changes,
    /// The in-the-moment readings: the key of the best hypothesis of the beam
    /// a short time later (see `EvalConfig::offer_lag`), and the chord of that beam's best chord hypothesis.
    pub now: Changes,
    /// The reading ranked first at the end, traced back from the hypothesis ranked first at the end.
    pub top: Changes,
    /// The changes of the in-the-moment key, by kind.
    #[serde(default)]
    pub now_key: NowKeyChanges,
    /// The changes of the in-the-moment key over the frames whose key is settled
    /// at the interpretive margin, passing over open frames (see `key_status`).
    #[serde(default)]
    pub settled_key: u64,
    /// The committed key at the time, its key held by the best hypothesis and changed only on a lead
    /// beyond the interpretive margin (see `committed_key`). Set by the runner.
    #[serde(default)]
    pub committed_key: KeyAtTime,
}

/// The frame labels of each source of one piece.
pub struct StabilitySources<'a> {
    pub expert: &'a [Option<Label>],
    pub now: &'a [Option<Label>],
    pub top: &'a [Option<Label>],
    /// The key status of each frame at the moment.
    pub key_status: &'a [Option<KeyStatus>],
}

impl Stability {
    pub fn merge(&mut self, other: &Stability) {
        self.bars += other.bars;
        for (mine, theirs) in
            [(&mut self.expert, other.expert), (&mut self.now, other.now), (&mut self.top, other.top)]
        {
            mine.key += theirs.key;
            mine.chord += theirs.chord;
        }
        self.now_key.merge(&other.now_key);
        self.settled_key += other.settled_key;
        self.committed_key.merge(&other.committed_key);
    }
}

/// Counts the changes of one piece.
pub fn stability(
    analysis: &Analysis,
    piece: &BenchPiece,
    sources: &StabilitySources,
    config: &EvalConfig,
) -> Stability {
    let now_chords = now_chord_frames(analysis, piece, sources.expert.len(), config);
    let now_chords = now_chords.iter().zip(sources.expert).map(|(chord, expert)| expert.and(*chord));
    let now = label_changes(sources.expert, sources.now);
    Stability {
        bars: piece.measures.len() as u64,
        expert: label_changes(sources.expert, sources.expert),
        now: Changes { chord: count_changes(now_chords), ..now },
        top: label_changes(sources.expert, sources.top),
        now_key: now_key_changes(analysis, piece, (sources.expert, sources.now), config),
        settled_key: settled_key_changes(
            sources.expert,
            sources.now,
            sources.key_status,
            config.offers.interpretive_margin,
        ),
        committed_key: KeyAtTime::default(),
    }
}

/// Counts the key and chord changes of `frames` over the frames that `expert` labels.
fn label_changes(expert: &[Option<Label>], frames: &[Option<Label>]) -> Changes {
    let labeled: Vec<Option<Label>> = expert.iter().zip(frames).map(|(e, f)| e.and(*f)).collect();
    Changes {
        key: count_changes(labeled.iter().map(|l| l.map(|l| l.key))),
        chord: count_changes(labeled.iter().map(|l| l.as_ref().map(ChordName::of))),
    }
}

/// Returns, for each frame, the chord that the best chord hypothesis of the beam
/// a short time later gives its slice.
fn now_chord_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<Option<ChordName>> {
    let slices = &piece.slices;
    let at_slice = |at: usize| {
        let best =
            analysis.layers.chord.ranking(lagged_slice(slices, at, config.offers.offer_lag))?.first()?;
        let reading = chord_reading_at(analysis, best, at)?;
        let (root, quality) = (reading.chord.root, reading.chord.quality);
        Some(ChordName { root, quality, inversion: reading.chord.inversion(reading.bass) })
    };
    let per_slice: Vec<Option<ChordName>> = (0..slices.len()).map(at_slice).collect();
    slice_values_by_frame(slices, count, &per_slice)
}

/// Counts the consecutive pairs of values that are both present and differ.
pub fn count_changes<T: PartialEq>(values: impl Iterator<Item = Option<T>>) -> u64 {
    let values: Vec<Option<T>> = values.collect();
    let is_change = |pair: &[Option<T>]| matches!(pair, [Some(a), Some(b)] if a != b);
    values.windows(2).filter(|pair| is_change(pair)).count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;

    fn key(name: &str) -> Key {
        Key::parse(name, "major").unwrap()
    }

    #[test]
    fn a_change_needs_two_different_values() {
        assert_eq!(count_changes([Some(key("C")), Some(key("G")), Some(key("G"))].into_iter()), 1);
    }

    #[test]
    fn a_gap_breaks_the_pair() {
        assert_eq!(count_changes([Some(key("C")), None, Some(key("G"))].into_iter()), 0);
    }

    fn label(key: &str) -> Option<Label> {
        let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
        Some(Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root))
    }

    #[test]
    fn frames_the_expert_leaves_unlabeled_do_not_count() {
        let changes = label_changes(&[label("C"), None, label("C")], &[label("C"), label("G"), label("C")]);
        assert_eq!(changes.key, 0);
    }

    #[test]
    fn merging_adds_bars() {
        let mut stability = Stability { bars: 2, ..Stability::default() };
        stability.merge(&Stability { bars: 3, ..Stability::default() });
        assert_eq!(stability.bars, 5);
    }

    #[test]
    fn merging_adds_changes_of_each_source() {
        let mut stability = Stability { now: Changes { key: 1, chord: 2 }, ..Stability::default() };
        stability.merge(&Stability { now: Changes { key: 3, chord: 4 }, ..Stability::default() });
        assert_eq!(stability.now, Changes { key: 4, chord: 6 });
    }
}
