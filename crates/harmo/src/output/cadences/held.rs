//! The cadences of the readings held after each slice, each with the moments at which it is held.

use crate::heard::Heard;
use crate::output::cadences::{CadenceContext, CadencePlaceOutput, place};
use crate::readers::cadence::Cadence;
use serde::Serialize;

/// A cadence that the main line as it stood after some slice has.
#[derive(Serialize)]
pub struct HeldCadenceOutput {
    #[serde(flatten)]
    pub place: CadencePlaceOutput,
    /// The runs of moments at which the line has the cadence,
    /// each given by the indices of its first and last slice.
    pub moments: Vec<(usize, usize)>,
}

/// Lists every cadence of the readings held after each slice, given as `held_by_slice`, in order of arrival and then of the first
/// moment at which it is held. A cadence counts from the last slice that begins within the offer lag of
/// its arrival, so that it is judged on as much music as a cadence of the main line.
pub fn held_cadences(context: &CadenceContext, held_by_slice: &[Vec<Cadence>]) -> Vec<HeldCadenceOutput> {
    let mut held: Vec<(Cadence, Vec<(usize, usize)>)> = Vec::new();
    for (at, cadences) in held_by_slice.iter().enumerate() {
        for &cadence in cadences {
            let known = held.iter().position(|(other, _)| *other == cadence);
            let index = known.unwrap_or_else(|| {
                held.push((cadence, Vec::new()));
                held.len() - 1
            });
            extend_runs(&mut held[index].1, at);
        }
    }
    held.sort_by_key(|(cadence, runs)| (cadence.slice, runs[0].0));
    held.iter()
        .map(|(cadence, runs)| HeldCadenceOutput { place: place(context, cadence), moments: runs.clone() })
        .collect()
}

/// Returns the cadences of the main line as it stood after each slice.
pub fn cadences_held_by_slice(context: &CadenceContext) -> Vec<Vec<Cadence>> {
    let lag = context.config.offer_lag;
    let moments = Heard::moments(context.analysis, context.slices, 0.0);
    moments.map(|heard| context.line.cadences_after(&heard, lag)).collect()
}

/// Adds the moment `at` to runs of moments: to the last run when it ends just before, or as a new run.
pub(crate) fn extend_runs(runs: &mut Vec<(usize, usize)>, at: usize) {
    match runs.last_mut() {
        Some(last) if last.1 + 1 == at => last.1 = at,
        _ => runs.push((at, at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs_of(moments: &[usize]) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        moments.iter().for_each(|&at| extend_runs(&mut runs, at));
        runs
    }

    #[test]
    fn consecutive_moments_make_one_run() {
        assert_eq!(runs_of(&[3, 4, 5]), vec![(3, 5)]);
    }

    #[test]
    fn a_cadence_held_again_after_a_break_begins_a_new_run() {
        assert_eq!(runs_of(&[3, 4, 7]), vec![(3, 4), (7, 7)]);
    }
}
