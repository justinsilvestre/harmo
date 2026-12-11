//! Counts both sides of the places where the bass moves on a beat: whether the main analyst
//! changes root there, and whether the reading ranked first at the end does, so that a rule reading a moving bass
//! as a new harmony can be weighed by the changes it would find against those it would invent.

use super::missed_chord::onset::last_bass_class;
use super::missed_chord::{ONSET_REACH, has_root_change_near};
use super::piece::context::PieceContext;
use harmo::pitch::pitch_class;
use harmo::score::frames::FRAME;
use harmo::theory::chord::Chord;
use serde::Serialize;

/// Sites at one metric level, by whether the new bass belongs to the chord the reading ranked first at the end held
/// just before it (index 1) or not (index 0).
#[derive(Clone, Debug, Default, Serialize)]
pub struct BassSiteTally {
    pub by_membership: [ChangeCells; 2],
}

/// Sites by who changes root there, within a sixteenth.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ChangeCells {
    pub both: u64,
    pub analyst_only: u64,
    pub engine_only: u64,
    pub neither: u64,
}

/// Tallies, by metric level, the slices on a beat where the bass is attacked on a new pitch class
/// and the analysts agree on the label.
pub fn tally_bass_sites(context: &PieceContext) -> [BassSiteTally; 5] {
    let mut tally: [BassSiteTally; 5] = Default::default();
    let (main, top, slices) = (context.main_frames(), &context.top, &context.piece.slices);
    let reach = (ONSET_REACH / FRAME).round() as usize;
    for (index, slice) in slices.iter().enumerate() {
        let frame = (slice.start / FRAME).round() as usize;
        let Some(bass) = slice.bass().filter(|b| b.attacked && slice.metric_level >= 2) else { continue };
        let is_labeled = |f: usize| main.get(f).is_some_and(|l| l.is_some()) && !context.is_disagreement(f);
        if frame == 0 || !is_labeled(frame) || !is_labeled(frame - 1) {
            continue;
        }
        if last_bass_class(&slices[..index]) == Some(pitch_class(bass.tpc)) {
            continue;
        }
        let held = top[frame - 1].map(|l| Chord::new(l.root, l.quality));
        let is_member = held.is_some_and(|c| c.member_index_enharmonic(bass.tpc).is_some()) as usize;
        let cells = &mut tally[slice.metric_level as usize].by_membership[is_member];
        cells.add(has_root_change_near(main, frame, reach), has_root_change_near(top, frame, reach));
    }
    tally
}

impl ChangeCells {
    fn add(&mut self, analyst: bool, engine: bool) {
        match (analyst, engine) {
            (true, true) => self.both += 1,
            (true, false) => self.analyst_only += 1,
            (false, true) => self.engine_only += 1,
            (false, false) => self.neither += 1,
        }
    }

    pub fn merge(&mut self, other: &ChangeCells) {
        self.both += other.both;
        self.analyst_only += other.analyst_only;
        self.engine_only += other.engine_only;
        self.neither += other.neither;
    }
}

impl BassSiteTally {
    pub fn merge(&mut self, other: &BassSiteTally) {
        (0..2).for_each(|i| self.by_membership[i].merge(&other.by_membership[i]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_only_the_analyst_makes_counts_as_analyst_only() {
        let mut cells = ChangeCells::default();
        cells.add(true, false);
        assert_eq!((cells.analyst_only, cells.both, cells.engine_only), (1, 0, 0));
    }
}
