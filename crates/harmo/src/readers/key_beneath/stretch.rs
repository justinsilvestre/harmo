//! A stretch of neighboring chords in one key.

use crate::theory::key::Key;

#[derive(Clone, Copy)]
pub struct Stretch {
    pub key: Key,
    pub first: usize,
    pub last: usize,
}

/// Adds the chord at a place to the last stretch, or begins another where the key changes.
pub fn extend(stretches: &mut Vec<Stretch>, at: usize, key: Key) {
    match stretches.last_mut().filter(|last| last.key == key && last.last + 1 == at) {
        Some(last) => last.last = at,
        None => stretches.push(Stretch { key, first: at, last: at }),
    }
}
