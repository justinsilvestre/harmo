//! The state that a history leaves for what follows: everything the rules read of a hypothesis's past
//! once a new segment opens after it. Two histories that open the same reading on the same slice and leave
//! the same state score alike from then on, so the search can follow one and keep the other as a branch.
//!
//! Beyond the new segment itself, the rules read only this of the past:
//! - of the segment before the new one, the chord where the new segment opens on a single line
//!   (`chord.implied_harmony`), whether a dominant triad moving to the new tonic after the raised fourth is charged
//!   (`key.raised_fourth`), and the degree it tonicizes where the new segment is that degree's own chord
//!   (`function.diatonic_preference`);
//! - of the key held (`memory.key_held`): the key, how long its area has lasted up to 16 quarter notes
//!   (`key.area_duration`), what `key.held_departure` still reads of the key before (`key_before_read`), whether its tonic has sounded (`key.absent_tonic`), whether a cadence
//!   or a phrase ending has confirmed it (`key.unconfirmed_departure`), and whether it opened the piece;
//! - of the open items (`memory.open_items`), whether a root-position dominant or a tonic six-four waits for its
//!   completion. The goal a dominant awaits is not read: the goal scored at the next transition is the one that
//!   the new segment leaves.

use crate::engine::model::{HeldBass, KeySegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::memory::key::KeyMemory;
use crate::rules::key::held::departure::{RULES as HELD_DEPARTURE, key_before_read};
use crate::rules::key::modulation::{RULES as MODULATION, reads_area_length};
use crate::rules::key::raised_fourth::is_charged;
use std::hash::{Hash, Hasher};

/// How long an area must last before `key.area_duration` stops reading its length, in quarter notes.
const ESTABLISHED: f64 = 16.0;

/// Returns a fingerprint of what the rules read, once `next` opens on the moment's slice, of a history that
/// ends in `previous` and remembers `memory` once `previous` closes; `held_bass` is the bass held into the
/// new segment from `previous`, part of the new segment itself.
pub fn onward_state(
    (moment, readers): (&Moment, &Readers),
    (previous, memory): (&KeySegment, &KeyMemory),
    next: &Reading,
    held_bass: Option<HeldBass>,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    held_bass.hash(&mut hasher);
    hash_previous(moment, previous, next, &mut hasher);
    let memory = memory.entering(next.function.key, moment.index as u32);
    key_before_read(&memory, (moment.index as u32, next.chord), &readers.departure).hash(&mut hasher);
    readers.area_length.then(|| area_length(&memory)).hash(&mut hasher);
    hash_memory(moment, &memory, &mut hasher);
    hasher.finish()
}

/// What the rules' parameters decide about what they read of the past.
pub struct Readers {
    /// The parameters of `key.held_departure`.
    pub departure: Vec<f64>,
    /// Whether `key.area_duration` reads how long an area has lasted.
    pub area_length: bool,
}

impl Readers {
    pub fn of(rules: &RuleSet) -> Readers {
        Readers {
            departure: rules.params_of(&HELD_DEPARTURE[0]),
            area_length: reads_area_length(&rules.params_of(&MODULATION[1])),
        }
    }
}

/// Returns how long the area held has lasted, as far as `key.area_duration` reads it.
pub fn area_length(memory: &KeyMemory) -> i64 {
    (memory.held.heard.min(ESTABLISHED) * 1e4).round() as i64
}

fn hash_previous(moment: &Moment, previous: &KeySegment, next: &Reading, hasher: &mut impl Hasher) {
    moment.slice().is_single_line().then_some(previous.heard.chord).hash(hasher);
    is_charged(&previous.reading(), next, &moment.slices[..moment.index]).hash(hasher);
    let tonicized = previous.function.tonicized.filter(|target| {
        next.function.tonicized.is_none()
            && previous.function.key == next.function.key
            && target.tonic == next.chord.root
    });
    tonicized.hash(hasher);
}

fn hash_memory(moment: &Moment, memory: &KeyMemory, hasher: &mut impl Hasher) {
    let held = &memory.held;
    held.key.hash(hasher);
    held.opens_piece.hash(hasher);
    held.tonic_heard.hash(hasher);
    held.cadence.map(|arrival| arrival.level).hash(hasher);
    held.six_four.is_some().hash(hasher);
    (moment.slices[held.start as usize].phrase == moment.slice().phrase).hash(hasher);
    memory.open.dominant.is_some().hash(hasher);
    memory.open.six_four.is_some().hash(hasher);
}
