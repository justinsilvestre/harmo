//! Parents kept apart because they hear the key they hold as having begun at different places
//! (see `Config::hearing_parent_margin`).

use crate::engine::moment::Moment;
use crate::engine::parents::Parent;
use crate::engine::search::Config;
use crate::engine::search::exits::{Exits, KeyExit, Predecessor, best_of};
use crate::engine::search::proposals::Opening;
use crate::theory::key::Key;
use std::ops::Range;

/// What a hypothesis has heard of the recent music, for telling hearings apart:
/// the key it holds once its last segment closes, where that key's area began,
/// and a fingerprint of the chords it hears over the recent music, without their keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hearing {
    pub key: Key,
    pub area_start: u32,
    pub chords: u64,
}

/// For one new reading, where the area of its key began for each exit that already holds that key,
/// and how far below the best parent's lead-in a parent heard from another place may fall.
pub struct HearingParents<'a> {
    exits: &'a Exits,
    starts: Vec<Option<u32>>,
    margin: f32,
}

impl<'a> HearingParents<'a> {
    /// Returns the area starts for a new reading, or none when `Config::hearing_parent_margin` is off.
    /// A reading in the key an exit holds continues that key's area. One in another key begins an area
    /// there: the exit has no other hearing of the key, and no parent is kept apart for it.
    pub fn of(exits: &'a Exits, opening: &Opening, config: &Config) -> HearingParents<'a> {
        let margin = config.hearing_parent_margin;
        let key = opening.reading.function.key;
        let start = |h: &Hearing| (h.key == key).then_some(h.area_start);
        let starts = match margin > 0.0 && exits.hearings.len() == exits.keys.len() {
            true => exits.hearings.iter().map(start).collect(),
            false => Vec::new(),
        };
        HearingParents { exits, starts, margin }
    }

    /// Adds to the parents among the exits at `positions`, when the best parent already holds the new
    /// reading's key, for each other place where that key's area began, the best hypothesis that holds
    /// the key from there and hears the recent chords as the best parent does, while its lead-in falls
    /// within the margin of the best parent's. Each is held at the best parent's level and costs nothing
    /// beyond its lead-in.
    pub fn add(&self, scored: &[Predecessor], positions: Range<usize>, found: &mut Vec<Parent>) {
        if self.starts.is_empty() || found.is_empty() {
            return;
        }
        let exits = self.exits;
        let follows = |p: &Predecessor| exits.chords[exits.keys[p.exit].chord_exit].follows_bass;
        let start_of = |i: usize| self.starts[scored[i].exit];
        let chords_of = |i: usize| exits.hearings[scored[i].exit].chords;
        let (best, level) = (found[0].position, found[0].level);
        if start_of(best).is_none() {
            return;
        }
        let floor = scored[best].score.total() - self.margin;
        let mut starts: Vec<u32> = found.iter().filter_map(|p| start_of(p.position)).collect();
        loop {
            let is_new = |i: &usize| {
                start_of(*i).is_some_and(|start| !starts.contains(&start)) && chords_of(*i) == chords_of(best)
            };
            let Some(parent) = best_of(scored, &mut positions.clone().filter(is_new), &follows) else {
                break;
            };
            if scored[parent].score.total() < floor {
                break;
            }
            starts.extend(start_of(parent));
            found.push(Parent { position: parent, cost: 0.0, level });
        }
    }
}

/// Returns what each exit's hypothesis has heard once its last segment closes on the moment's slice,
/// with its chords over the last `window` quarter notes. The exit from the start of the piece
/// has heard nothing: it is the only exit there, and none is returned.
pub fn hearings(exits: &Exits, moment: &Moment, window: f64) -> Vec<Hearing> {
    let hearing = |exit: &KeyExit| {
        let segment = exit.segment.as_ref()?;
        let memory = moment.layers.key_memory.get(exit.hypothesis).after(segment, moment.slices);
        let chords = crate::engine::search::exits::history_print(moment, exit.hypothesis, window, false);
        Some(Hearing { key: memory.held.key, area_start: memory.held.start, chords })
    };
    exits.keys.iter().map_while(hearing).collect()
}
