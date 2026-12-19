//! Explains why no hypothesis in the beam holds an analyst's reading,
//! from the hypotheses the search pruned.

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
