//! A set of keys, one bit for each.

use crate::theory::key::{Key, Mode};

/// The lowest tonic a key of the set may have on the line of fifths; the keys reach 64 fifths above it.
const LOWEST_TONIC: i32 = -32;

/// A set of keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeySet(u128);

fn bit(key: Key) -> u128 {
    let offset = key.tonic - LOWEST_TONIC;
    assert!((0..64).contains(&offset), "tonic {} out of range", key.name());
    1 << (offset * 2 + i32::from(key.mode == Mode::Minor))
}

fn key_of(index: u32) -> Key {
    let mode = if index % 2 == 1 { Mode::Minor } else { Mode::Major };
    Key::new(index as i32 / 2 + LOWEST_TONIC, mode)
}

impl KeySet {
    /// The set that holds the key alone.
    pub fn one(key: Key) -> KeySet {
        KeySet(bit(key))
    }

    /// The keys of either set.
    pub fn union(self, other: KeySet) -> KeySet {
        KeySet(self.0 | other.0)
    }

    /// The keys of this set that the other lacks.
    pub fn without(self, other: KeySet) -> KeySet {
        KeySet(self.0 & !other.0)
    }

    /// The keys of both sets.
    pub fn intersection(self, other: KeySet) -> KeySet {
        KeySet(self.0 & other.0)
    }

    pub fn contains(self, key: Key) -> bool {
        self.0 & bit(key) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The keys of the set, the lowest on the line of fifths first.
    pub fn iter(self) -> impl Iterator<Item = Key> {
        let mut mask = self.0;
        std::iter::from_fn(move || {
            let index = (mask != 0).then(|| mask.trailing_zeros())?;
            mask &= mask - 1;
            Some(key_of(index))
        })
    }
}

impl FromIterator<Key> for KeySet {
    fn from_iter<I: IntoIterator<Item = Key>>(keys: I) -> KeySet {
        keys.into_iter().fold(KeySet::default(), |set, key| set.union(KeySet::one(key)))
    }
}
