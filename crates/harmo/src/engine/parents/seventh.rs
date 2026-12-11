//! Parents kept apart because they hear a seventh that has sounded as a member of its chord
//! (see `Config::seventh_parent_margin`).

use crate::engine::chord::hooks::RivalKind;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::parents::Parent;
use crate::engine::search::Config;
use crate::engine::search::exits::{Exits, Predecessor, best_of};
use crate::theory::chord::Quality;
use std::hash::{Hash, Hasher};
use std::ops::Range;

/// How a hypothesis hears the chords of the recent music, for finding hearings that differ only in their sevenths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeventhHearing {
    /// A fingerprint of each segment's triad (root, third and fifth), bass, key and function,
    /// and the slice where each segment after the first begins.
    pub triads: u64,
    /// One bit per segment, latest first: set where the segment is heard as a seventh chord.
    pub sevenths: u32,
    /// The same, set where that seventh has sounded in the segment.
    pub heard: u32,
    /// The same, set where the seventh above the segment's root sounds in every slice of the segment so far.
    pub throughout: u32,
    /// The same, set where that seventh sounds in the segment's first slice.
    pub at_onset: u32,
}

impl SeventhHearing {
    /// Reports whether this hearing hears the same triads as `best` and differs from it only by hearing,
    /// as chord members, sevenths that have sounded.
    #[cfg(test)]
    fn adds_heard_sevenths(&self, best: &SeventhHearing) -> bool {
        self.differs_in_heard_sevenths(best, false)
    }

    /// Reports whether this hearing hears the same triads as `best` and differs from it only by hearing,
    /// as chord members, sevenths that have sounded, or, where `omits` is true, by leaving out sevenths that `best` hears.
    fn differs_in_heard_sevenths(&self, best: &SeventhHearing, omits: bool) -> bool {
        let added = self.sevenths & !best.sevenths;
        let left_out = best.sevenths & !self.sevenths;
        let may_leave_out = omits && left_out & (best.throughout | best.at_onset) == 0;
        self.triads == best.triads && (may_leave_out || left_out == 0) && added & !self.heard == 0
    }
}

/// Returns how each exit's hypothesis hears the chords of the last `window` quarter notes.
/// The exit from the start of the piece has heard nothing: it is the only exit there, and none is returned.
pub fn seventh_hearings(exits: &Exits, moment: &Moment, window: f64) -> Vec<SeventhHearing> {
    let hearing = |exit: &crate::engine::search::exits::KeyExit| {
        exit.segment.as_ref()?;
        Some(seventh_hearing(moment, exit.hypothesis, window))
    };
    exits.keys.iter().map_while(hearing).collect()
}

fn seventh_hearing(moment: &Moment, hypothesis: KeyHypothesisId, window: f64) -> SeventhHearing {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let since = moment.slice().start - window;
    let mut hearing = SeventhHearing { triads: 0, sevenths: 0, heard: 0, throughout: 0, at_onset: 0 };
    let (mut last, mut index, mut end) = (hypothesis, 0, moment.index + 1);
    while last != KeyHypothesisId::NONE && index < u32::BITS {
        let segment = moment.layers.segment(last);
        let chord = segment.heard.chord;
        chord.root.hash(&mut hasher);
        let template = chord.quality.template();
        template[..template.len().min(3)].hash(&mut hasher);
        segment.heard.bass_tpc().hash(&mut hasher);
        segment.function.hash(&mut hasher);
        if template.len() == 4 && !is_augmented_sixth(chord.quality) {
            hearing.sevenths |= 1 << index;
            if segment.heard.has_heard_member(3) {
                hearing.heard |= 1 << index;
            }
            let seventh = crate::pitch::pitch_class(chord.root + template[3]);
            let sounds = |slice: &crate::score::slicing::Slice| {
                slice.notes.iter().any(|n| crate::pitch::pitch_class(n.tpc) == seventh)
            };
            if moment.slices[segment.heard.start as usize..end].iter().all(sounds) {
                hearing.throughout |= 1 << index;
            }
            if sounds(&moment.slices[segment.heard.start as usize]) {
                hearing.at_onset |= 1 << index;
            }
        }
        if moment.slices[segment.heard.start as usize].start <= since {
            break;
        }
        segment.heard.start.hash(&mut hasher);
        end = segment.heard.start as usize;
        last = moment.layers.key.get(last).previous;
        index += 1;
    }
    hearing.triads = hasher.finish();
    hearing
}

fn is_augmented_sixth(quality: Quality) -> bool {
    matches!(quality, Quality::ItalianSixth | Quality::FrenchSixth | Quality::GermanSixth)
}

impl Exits {
    /// Adds to the parents among the exits at `positions`, for each other way of hearing sevenths over the
    /// recent music, the best hypothesis that hears the same triads, basses and keys as the best parent and
    /// differs from it only by hearing, as chord members, sevenths that have sounded, while its lead-in falls
    /// within `Config::seventh_parent_margin` of the best parent's. Its new segment is held as `Config::seventh_parent_kind` gives.
    pub(super) fn add_seventh_parents(
        &self,
        scored: &[Predecessor],
        positions: Range<usize>,
        found: &mut Vec<Parent>,
        config: &Config,
    ) {
        let margin = config.seventh_parent_margin;
        let level =
            crate::engine::parents::rival_level(config.seventh_parent_kind, found[0].level, &config.detail);
        let (Some(level), true) = (level, margin > 0.0) else { return };
        let hearing_of = |i: usize| self.seventh_hearings.get(scored[i].exit);
        let Some(best) = hearing_of(found[0].position).copied() else { return };
        let follows = |p: &Predecessor| self.chords[self.keys[p.exit].chord_exit].follows_bass;
        let floor = scored[found[0].position].score.total() - margin;
        let same_triads = |h: &&SeventhHearing| h.triads == best.triads;
        let mut heard: Vec<u32> = found
            .iter()
            .filter_map(|p| hearing_of(p.position))
            .filter(same_triads)
            .map(|h| h.sevenths)
            .collect();
        loop {
            let is_new = |i: &usize| {
                let differs =
                    |h: &SeventhHearing| h.differs_in_heard_sevenths(&best, config.seventh_parent_omits > 0);
                hearing_of(*i).is_some_and(|h| differs(h) && !heard.contains(&h.sevenths))
            };
            let Some(parent) = best_of(scored, &mut positions.clone().filter(is_new), &follows) else {
                break;
            };
            if scored[parent].score.total() < floor {
                break;
            }
            heard.extend(hearing_of(parent).map(|h| h.sevenths));
            let omits = hearing_of(parent).is_some_and(|h| best.sevenths & !h.sevenths != 0);
            let level = match (omits, config.seventh_parent_omits) {
                (true, 2) => {
                    crate::engine::parents::rival_level(RivalKind::Detail, found[0].level, &config.detail)
                }
                _ => Some(level),
            };
            let Some(level) = level else { continue };
            if !found.iter().any(|p| p.position == parent) {
                found.push(Parent { position: parent, cost: 0.0, level });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hearing(sevenths: u32, heard: u32) -> SeventhHearing {
        SeventhHearing { triads: 1, sevenths, heard, throughout: 0, at_onset: 0 }
    }

    #[test]
    fn a_hearing_may_add_a_seventh_that_has_sounded() {
        assert!(hearing(0b10, 0b10).adds_heard_sevenths(&hearing(0, 0)));
    }

    #[test]
    fn a_hearing_may_not_add_a_seventh_that_has_not_sounded() {
        assert!(!hearing(0b10, 0).adds_heard_sevenths(&hearing(0, 0)));
    }

    #[test]
    fn a_hearing_may_not_leave_out_a_seventh_the_best_hears() {
        assert!(!hearing(0b10, 0b10).adds_heard_sevenths(&hearing(0b11, 0b11)));
    }

    #[test]
    fn a_hearing_of_other_triads_is_not_kept() {
        let other = SeventhHearing { triads: 2, ..hearing(0b1, 0b1) };
        assert!(!other.adds_heard_sevenths(&hearing(0, 0)));
    }
}
