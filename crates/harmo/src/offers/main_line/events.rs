//! The cadences and phrase endings that the main line makes, as it stood at each moment and once the whole piece is heard.

use super::{LineChord, MainLine, segments_of};
use crate::engine::search::Analysis;
use crate::heard::Heard;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::reader::{CadenceListener, judgments_in};
use crate::readers::phrase::conditions::is_ending;
use crate::score::slicing::Slice;

/// The judgments behind the cadences that a line makes, each judged on `lag` quarter notes after its arrival.
pub fn judgments_of(line: &[LineChord], slices: &[Slice], lag: f64) -> Vec<Judgment> {
    judgments_in(&segments_of(line), slices, lag)
}

/// The slices at which a line that stands once the whole piece has been heard ends a phrase.
pub fn endings_of(line: &[LineChord], (analysis, slices): (&Analysis, &[Slice]), lag: f64) -> Vec<usize> {
    let judgments = judgments_of(line, slices, lag);
    let last = slices.len().saturating_sub(1);
    let ends = |&now: &usize| is_ending(&Heard::through(analysis, slices, now, last), &judgments, lag);
    (0..slices.len()).filter(ends).collect()
}

impl MainLine<'_> {
    /// The cadences heard arriving at each slice in the line as it stood `lag` quarter notes later.
    pub fn cadences_at_each_moment(&self, analysis: &Analysis, lag: f64) -> Vec<Cadence> {
        let mut listener = CadenceListener::default();
        let hear = |heard: Heard| listener.hear(&heard, &segments_of(&self.after(heard.last())), lag);
        Heard::moments(analysis, self.slices, lag).filter_map(hear).collect()
    }

    /// The slices at which the line as it stood `judged_lag` quarter notes later ends a phrase.
    pub fn endings_at_each_moment(&self, analysis: &Analysis, (judged_lag, lag): (f64, f64)) -> Vec<usize> {
        let ends = |heard: &Heard| {
            let judgments = judgments_of(&self.after(heard.last()), heard.slices(), lag);
            is_ending(heard, &judgments, lag)
        };
        let moments = Heard::moments(analysis, self.slices, judged_lag);
        moments.filter(|heard| ends(heard)).map(|heard| heard.now()).collect()
    }

    /// The cadences of the line as it stands after the slice heard now that arrived at least `lag` quarter notes before the
    /// music heard ends, so that each is judged on as much music as a cadence of the whole line.
    pub fn cadences_after(&self, heard: &Heard, lag: f64) -> Vec<Cadence> {
        let slices = heard.slices();
        let is_judged = |c: &Cadence| heard.is_over() || heard.end() > slices[c.slice].start + lag + 1e-6;
        let judgments = judgments_of(&self.after(heard.now()), slices, lag);
        judgments.iter().map(Judgment::cadence).filter(is_judged).collect()
    }
}
