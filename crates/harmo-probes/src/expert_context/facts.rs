//! What the expert-context probe takes from the main expert's analysis at each slice,
//! using only the expert's labels and cadences up to the slice.

use harmo::pitch::pitch_class;
use harmo::readers::cadence::CadenceKind;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::chord::Chord;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;

/// How many of the expert's latest chord changes set the pace.
const PACE_CHANGES: usize = 8;
/// The fewest changes heard before the pace is known.
const PACE_LEAST: usize = 4;
/// The pitch memory's half-life and reach, in quarter notes (`memory.pitch`'s defaults).
const HALF_LIFE: f64 = 16.0;
const REACH: f64 = 64.0;

/// The expert's context at each slice of a piece.
#[derive(Default)]
pub struct PieceContext {
    /// The key whose tonic the expert's last cadence arrived on, where the slice begins within a bar after it.
    pub phrase_tonic: Vec<Option<Key>>,
    /// The metric level at which the expert's chords have been changing before the slice.
    pub pace_level: Vec<Option<u8>>,
    /// For each key, the fading weight of each pitch class that the expert heard before the slice,
    /// in its phrase, as a chromatic member of an earlier chord in that key.
    pub explained: Vec<Vec<(Key, [f32; 12])>>,
    /// The metric level at which the notes have been sounding new harmonies before the slice.
    pub notes_pace: Vec<Option<u8>>,
    /// Whether the slice sounds a new harmony by the notes alone.
    pub new_harmony: Vec<bool>,
}

impl PieceContext {
    pub fn len(&self) -> usize {
        self.phrase_tonic.len()
    }

    /// The pace before slice `index`: the expert's (source 0) or the notes' (source 1).
    pub fn pace(&self, source: f64, index: usize) -> Option<u8> {
        if source == 0.0 { self.pace_level[index] } else { self.notes_pace[index] }
    }
}

pub fn piece_context(piece: &BenchPiece) -> PieceContext {
    let labels: Vec<Option<Label>> = piece.slices.iter().map(|s| label_at(piece, s.start)).collect();
    PieceContext {
        phrase_tonic: phrase_tonics(piece),
        pace_level: pace_levels(piece),
        explained: (0..piece.slices.len()).map(|i| explained_at(&piece.slices, &labels, i)).collect(),
        notes_pace: harmo::memory::pace::pace_from_notes(&piece.slices),
        new_harmony: harmo::memory::pace::new_harmonies(&piece.slices),
    }
}

pub(crate) fn label_at(piece: &BenchPiece, time: f64) -> Option<Label> {
    let frame = ((time + 1e-6) / FRAME) as usize;
    piece.analyses[0].1.get(frame).copied().flatten()
}

fn phrase_tonics(piece: &BenchPiece) -> Vec<Option<Key>> {
    let mut tonics = vec![None; piece.slices.len()];
    let Some(cadences) = &piece.cadence_labels else { return tonics };
    let closes_on_tonic =
        |kind: Option<CadenceKind>| matches!(kind, None | Some(CadenceKind::Pac) | Some(CadenceKind::Iac));
    for cadence in cadences.labels.iter().filter(|c| closes_on_tonic(c.kind)) {
        let Some(label) = label_at(piece, cadence.time) else { continue };
        let key = label.tonicized.unwrap_or(label.key);
        if label.root != key.tonic {
            continue;
        }
        let bar = piece.measures.iter().rev().find(|m| m.start <= cadence.time + 1e-6);
        let reach = bar.map_or(4.0, |m| m.nominal_duration());
        for (at, slice) in piece.slices.iter().enumerate() {
            if slice.start > cadence.time + 1e-6 && slice.start <= cadence.time + reach + 1e-6 {
                tonics[at] = Some(key);
            }
        }
    }
    tonics
}

/// Returns, for each slice, the metric level reached by three in four of the expert's last chord changes
/// before it, once enough have been heard.
fn pace_levels(piece: &BenchPiece) -> Vec<Option<u8>> {
    let frames = &piece.analyses[0].1;
    let chord = |label: &Option<Label>| label.map(|l| (l.root, l.quality));
    let changes: Vec<(f64, u8)> = (1..frames.len())
        .filter(|&f| frames[f].is_some() && chord(&frames[f]) != chord(&frames[f - 1]))
        .filter_map(|f| {
            let time = f as f64 * FRAME;
            let at = piece.slices.partition_point(|s| s.start < time - 1e-6);
            let slice = piece.slices.get(at).filter(|s| (s.start - time).abs() < 1e-6)?;
            Some((time, slice.metric_level))
        })
        .collect();
    let level_before = |slice: &Slice| {
        let heard = changes.partition_point(|(time, _)| *time < slice.start - 1e-6);
        let recent = &changes[heard.saturating_sub(PACE_CHANGES)..heard];
        (recent.len() >= PACE_LEAST).then(|| {
            let mut levels: Vec<u8> = recent.iter().map(|(_, level)| *level).collect();
            levels.sort_unstable();
            levels[levels.len() / 4]
        })
    };
    piece.slices.iter().map(level_before).collect()
}

/// Returns, for each key, the fading weight of the pitch classes that the expert heard before slice
/// `index`, in its phrase and within the pitch memory's reach, as chromatic members of a chord in that key
/// other than the chord at the slice.
fn explained_at(slices: &[Slice], labels: &[Option<Label>], index: usize) -> Vec<(Key, [f32; 12])> {
    let slice = &slices[index];
    let mut explained: Vec<(Key, [f32; 12])> = Vec::new();
    let before = (0..index)
        .rev()
        .take_while(|&j| slices[j].phrase == slice.phrase)
        .take_while(|&j| slices[j].start + slices[j].duration > slice.start - REACH);
    for j in before {
        let Some(label) = labels[j].filter(|l| Some(*l) != labels[index]) else { continue };
        let chord = Chord::new(label.root, label.quality);
        let other = &slices[j];
        let weight =
            0.5f64.powf((slice.start - (other.start + other.duration / 2.0)) / HALF_LIFE) * other.duration;
        let is_explained = |tpc| chord.member_index(tpc).is_some() && !label.key.is_scale_tone(tpc);
        for note in other.notes.iter().filter(|n| is_explained(n.tpc)) {
            let at = match explained.iter().position(|(k, _)| *k == label.key) {
                Some(at) => at,
                None => {
                    explained.push((label.key, [0.0; 12]));
                    explained.len() - 1
                }
            };
            explained[at].1[pitch_class(note.tpc) as usize] += weight as f32;
        }
    }
    explained
}
