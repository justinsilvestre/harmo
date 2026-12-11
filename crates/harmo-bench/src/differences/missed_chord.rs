//! Finds the chords that the main analyst hears and the reading ranked first at the end does not:
//! the analyst changes root, the reading ranked first at the end keeps its own root through the change,
//! and so reads a wrong root under the analyst's new chord.
//!
//! This is a tag that cuts across the error kinds: a frame under a missed chord keeps its own kind
//! (usually a root or timing error), so that no other figure changes.

pub mod beam;
pub mod counts;
pub mod onset;
pub mod tally;

use harmo::pitch::Tpc;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;

/// How far, in quarter notes, the first-ranked reading's root change may fall from the analyst's
/// for the chord to count as heard: a sixteenth note.
pub const ONSET_REACH: f64 = 0.25;

/// A chord of the main analyst that the reading ranked first at the end does not hear.
#[derive(Clone, Debug, PartialEq)]
pub struct MissedChord {
    /// The frame at which the analyst's root changes.
    pub onset: usize,
    /// One past the last frame before the analyst's next root change or unlabeled frame.
    pub end: usize,
    /// The frames of the chord where the analysts agree and the reading ranked first at the end has another root.
    pub frames: Vec<usize>,
}

impl MissedChord {
    /// The chord's length in quarter notes, from its onset to the analyst's next root change.
    pub fn length(&self) -> f64 {
        (self.end - self.onset) as f64 * FRAME
    }
}

/// Returns the missed chords of a piece, given the main analyst's labels, the first-ranked reading's,
/// and whether the piece's analysts agree at each frame (or it has only one analyst).
pub fn find_missed_chords(
    main: &[Option<Label>],
    top: &[Option<Label>],
    is_agreed: impl Fn(usize) -> bool,
) -> Vec<MissedChord> {
    let reach = (ONSET_REACH / FRAME).round() as usize;
    let mut missed = Vec::new();
    for onset in root_onsets(main) {
        if has_root_change_near(top, onset, reach) {
            continue;
        }
        let root = main[onset].map(|l| l.root);
        let end = (onset..main.len()).find(|&f| main[f].map(|l| l.root) != root).unwrap_or(main.len());
        let is_wrong_root = |&f: &usize| top[f].is_some_and(|t| Some(t.root) != root) && is_agreed(f);
        let frames: Vec<usize> = (onset..end).filter(is_wrong_root).collect();
        if !frames.is_empty() {
            missed.push(MissedChord { onset, end, frames });
        }
    }
    missed
}

/// Returns the frames at which a label begins whose root differs from the previous label's.
fn root_onsets(main: &[Option<Label>]) -> Vec<usize> {
    let mut onsets = Vec::new();
    let mut previous: Option<Tpc> = None;
    for (frame, label) in main.iter().enumerate() {
        let Some(label) = label else {
            continue;
        };
        if previous.is_some_and(|root| root != label.root) {
            onsets.push(frame);
        }
        previous = Some(label.root);
    }
    onsets
}

/// Reports whether the first-ranked reading's root changes within `reach` frames of `frame`.
pub fn has_root_change_near(top: &[Option<Label>], frame: usize, reach: usize) -> bool {
    let root = |f: usize| top.get(f).copied().flatten().map(|l| l.root);
    let first = frame.saturating_sub(reach).max(1);
    (first..=frame + reach).filter(|&f| f < top.len()).any(|f| root(f) != root(f - 1))
}
