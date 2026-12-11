//! Explains why no hypothesis in the beam holds an analyst's reading,
//! from the hypotheses the search pruned.

use harmo::engine::history::segment_at;
use harmo::engine::model::KeySegment;
use harmo::engine::rule::Layer;
use harmo::engine::search::Analysis;
use harmo::engine::search::pruning::{PruneCause, Pruned};
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// Why a reading is missing from the beam from which readings are offered.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Absence {
    /// The last hypotheses holding it were pruned because the beam was full of better ones,
    /// or because they fell further below the best than the beam's margin.
    /// `after` is how many quarter notes after the frame's slice began they were pruned.
    Width { after: f64 },
    /// The limit on chord hypotheses (see `Config::chord_hypothesis_width`) is what stopped
    /// the last hypotheses holding it: the beam already held as many chord hypotheses as it may,
    /// each read by a better hypothesis, and they read another.
    ChordHypotheses { after: f64 },
    /// No hypothesis gave the frame's slice the reading, and the limit on candidates
    /// (see `Config::candidate_limit`) dropped a new reading of the slice that holds it
    /// while keeping none that does.
    CutAtProposal,
    /// No hypothesis gave the frame's slice the reading, and the limit on candidates did not drop it there.
    NeverHeld,
}

/// Finds where the last hypotheses giving slice `at` a label that `is_reading` accepts were pruned,
/// between `at` and the slice `until` whose beam lacks it,
/// or `None` if no hypothesis ever gave it such a label.
/// Requires an analysis run with `Config::record_pruning`.
pub fn find_pruning(
    analysis: &Analysis,
    slices: &[Slice],
    (at, until): (usize, usize),
    is_reading: impl Fn(&Label) -> bool,
) -> Option<Absence> {
    let holds =
        |pruned: &Pruned| pruned_segment_at(analysis, pruned, at).is_some_and(|s| is_reading(&s.label()));
    let last = (at..=until).rev().find_map(|slice| {
        let dropped = analysis.pruned.get(slice)?;
        dropped.iter().find(|p| holds(p)).map(|p| (slice, p.cause))
    });
    let (slice, cause) = last?;
    let after = slices[slice].start - slices[at].start;
    Some(match cause {
        PruneCause::Width { layer: Layer::Key } | PruneCause::NearCopy | PruneCause::Margin => {
            Absence::Width { after }
        }
        PruneCause::Width { layer: Layer::Chord } => Absence::ChordHypotheses { after },
    })
}

fn pruned_segment_at(analysis: &Analysis, pruned: &Pruned, at: usize) -> Option<KeySegment> {
    let segment = pruned.segment;
    if segment.heard.start as usize <= at { Some(segment) } else { segment_at(analysis, pruned.previous, at) }
}
