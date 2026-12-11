//! The key changes of the readings held after each slice, each with the moments at which it is held.

use crate::heard::Heard;
use crate::output::cadences::CadenceContext;
use crate::output::cadences::held::extend_runs;
use crate::output::key::changes::{KeyChangeReading, key_change_readings};
use crate::output::phrases::PlaceOutput;
use serde::Serialize;

/// A key change that the reading held after some slice has.
#[derive(Serialize)]
pub struct HeldKeyChangeOutput {
    #[serde(flatten)]
    pub change: KeyChangeReading,
    /// The runs of moments at which the reading held has the key change,
    /// each given by the indices of its first and last slice.
    pub moments: Vec<(usize, usize)>,
}

/// Lists every key change of the readings held after each slice, in time order
/// and then in order of the first moment at which it is held.
pub fn held_key_changes(context: &CadenceContext) -> Vec<HeldKeyChangeOutput> {
    let mut held: Vec<HeldKeyChangeOutput> = Vec::new();
    for heard in Heard::moments(context.analysis, context.slices, 0.0) {
        let heard = heard.with_bars(&context.score.measures);
        let at = heard.now();
        for change in key_change_readings(heard.bars(), &heard.held_reading()) {
            let known = held.iter().rposition(|other| other.change == change);
            let index = known.unwrap_or_else(|| {
                held.push(HeldKeyChangeOutput { change, moments: Vec::new() });
                held.len() - 1
            });
            extend_runs(&mut held[index].moments, at);
        }
    }
    held.sort_by(|a, b| a.change.time.total_cmp(&b.change.time).then(a.moments[0].cmp(&b.moments[0])));
    held
}

/// Returns the first slice after which the reading held has a key change of the reading ranked first at the end:
/// the same passage between the same keys, wherever the reading held then begins the new key.
pub fn first_heard(
    context: &CadenceContext,
    held: &[HeldKeyChangeOutput],
    change: &KeyChangeReading,
) -> Option<PlaceOutput> {
    let same = held.iter().filter(|other| other.change.is_same_passage(change));
    let slice = same.map(|other| other.moments[0].0).min()?;
    Some(PlaceOutput {
        slice,
        time: context.slices[slice].start,
        measure: context.score.measures[context.slices[slice].measure].number.clone(),
    })
}
