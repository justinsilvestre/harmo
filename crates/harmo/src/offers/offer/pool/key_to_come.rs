//! The keys to come in which a common chord is heard again (docs/design/listener-state.md, "Pivot chords and where the
//! change is placed", decision 6), as the futures of a history tell them.
//!
//! A pivot is found from "the point of modulation; that is, the first chord that seems to be functioning more naturally in
//! the second key than in the first one", by backing up to the common chord before it (Kostka, Payne and Almén 2023, p. 304).
//! So two things are asked of a future:
//! - **The new key arrives.** From the chord at which the music turns to it, the music goes on in it until it is a key area
//!   (`entered_from`). A key that an applied chord only touches, and that comes about long after, is not what this chord
//!   turned to: with the applied chord "a change of tonic has not taken place" (p. 256).
//! - **The old key is not heard again first.** The same chord, "followed not by a modulation to G but by a cadence in C", is
//!   no pivot (p. 304, example 18-5). So every chord before the turn belongs to both keys, and no note is struck that
//!   tells the old key from the new one (`Futures::keys_to_come`).
//!
//! No distance is set: the sources give none, and more than one chord may form "a kind of pivot area" (Aldwell, Schachter and
//! Cadwallader 2019, p. 251).

use super::extended_tonicization::is_applied_in;
use super::futures::{Futures, Link, Tonics, lock};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::memory::key::play::Tonicized;
use crate::rules::key::sign::tells_old_key;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// The keys to come after each hypothesis whose chord is heard in a key, as found so far.
pub type KeysToCome = FastHashMap<(KeyHypothesisId, Key), Keys>;

/// Returns the keys that the music goes on in from a hypothesis until they are key areas, given those of the hypotheses
/// that follow it (`after`): the keys it holds as key areas itself, and those of `after` that it goes on in.
///
/// It goes on in a key that it holds in play or names its chord in. Once the key has lapsed, as an applied chord's goal does,
/// it goes on in it while its chord belongs to the key and no note tells the key established from it (`tells_old_key`): a
/// chord of both keys takes the music out of neither.
pub fn entered_from(heard: &Heard, hypothesis: KeyHypothesisId, after: Keys) -> Keys {
    let segment = heard.segment(hypothesis);
    let (chord, named) = (segment.heard.chord, segment.label().key.tonic);
    let play = heard.keys_in_play(hypothesis).map(|keys| keys.play);
    let established = play.filter(|play| !play.opening).map(|play| play.established);
    let in_play = Tonics::in_play(heard, hypothesis);
    let at = (hypothesis, heard.slice_of(hypothesis));
    let tells = |old: Key, key: Key| tells_old_key((old, key), (heard.slices(), at.1));
    let has_lapsed_only =
        |key: Key| is_diatonic(chord, key) && established.is_none_or(|old| !tells(old, key));
    let goes_on = |key: Key| {
        key.tonic == named
            || in_play.holds(key.tonic)
            || has_lapsed_only(key)
            || is_applied_in(heard, at, key)
    };
    after.filter(goes_on).with(Keys::areas_of(heard, hypothesis))
}

impl Futures {
    /// Returns the keys other than `key` in which the chord of a hypothesis, heard in `key`, may be heard again: those
    /// that a future of it turns to by a chord heard in them or applied to them, from which the music goes on in them
    /// until they are key areas (`entered_from`), where every chord between belongs to both keys and no note up to the
    /// turn tells `key` from them.
    pub fn keys_to_come(&self, heard: &Heard, (hypothesis, key): (KeyHypothesisId, Key)) -> Vec<Key> {
        let mut found = lock(&self.to_come);
        // A hypothesis is found once all that follow it are, on a stack of its own, since a piece may be longer than the
        // thread's stack allows.
        let mut waiting = vec![hypothesis];
        while let Some(&at) = waiting.last() {
            if found.contains_key(&(at, key)) {
                waiting.pop();
                continue;
            }
            let ahead =
                self.next_of(at).filter(|&(next, link)| self.is_before_turn(heard, (at, next, link), key));
            let unknown: Vec<_> =
                ahead.map(|(next, _)| next).filter(|&next| !found.contains_key(&(next, key))).collect();
            if unknown.is_empty() {
                let keys = self.to_come_at(heard, (at, key), &found);
                found.insert((at, key), keys);
                waiting.pop();
            }
            waiting.extend(unknown);
        }
        found[&(hypothesis, key)].keys().collect()
    }

    /// Whether the music is still before a turn to another key at a hypothesis that follows one heard in `key`: it goes
    /// on with the same chord, or with one heard in `key` that belongs to it.
    fn is_before_turn(
        &self,
        heard: &Heard,
        (at, next, link): (KeyHypothesisId, KeyHypothesisId, Link),
        key: Key,
    ) -> bool {
        let segment = heard.segment(next);
        !begins_chord(heard, (at, &segment, link))
            || other_key(&segment, key).is_none() && is_diatonic(segment.heard.chord, key)
    }

    /// Finds the keys to come after a hypothesis, those after each that follows it before a turn being `found`.
    fn to_come_at(&self, heard: &Heard, (at, key): (KeyHypothesisId, Key), found: &KeysToCome) -> Keys {
        let mut keys = Keys::default();
        for (next, link) in self.next_of(at) {
            let segment = heard.segment(next);
            let begins = begins_chord(heard, (at, &segment, link));
            if self.is_before_turn(heard, (at, next, link), key) {
                let is_common = |other| !begins || is_diatonic(segment.heard.chord, other);
                keys = keys.with(found[&(next, key)].filter(is_common));
            } else if let Some(other) = other_key(&segment, key)
                && self.entered[self.index_on_path(next)].holds(other)
            {
                keys = keys.with(Keys::of(other));
            }
        }
        let slice = self.slice_of(heard, at);
        keys.filter(|other| !tells_old_key((key, other), (heard.slices(), slice)))
    }
}

/// Whether a segment begins another chord than that of the hypothesis it follows.
pub(super) fn begins_chord(heard: &Heard, (at, segment, link): (KeyHypothesisId, &KeySegment, Link)) -> bool {
    match link {
        Link::Extends => false,
        Link::Opens => true,
        Link::Merged => segment.heard.chord != heard.segment(at).heard.chord,
    }
}

/// Returns the key other than `key` that a segment is in or tonicizes, the key first.
pub(super) fn other_key(segment: &KeySegment, key: Key) -> Option<Key> {
    let label = segment.label();
    [Some(label.key), label.tonicized].into_iter().flatten().find(|k| *k != key)
}

/// A set of keys, one bit for each, by tonic on the line of fifths and mode.
#[derive(Clone, Copy, Default)]
pub struct Keys(u128);

impl Keys {
    const LOWEST_TONIC: i32 = -32;

    pub fn of(key: Key) -> Keys {
        let index = (key.tonic - Keys::LOWEST_TONIC) * 2 + i32::from(key.mode == Mode::Minor);
        assert!((0..128).contains(&index), "key {} out of range", key.name());
        Keys(1 << index)
    }

    pub fn with(self, other: Keys) -> Keys {
        Keys(self.0 | other.0)
    }

    pub fn holds(self, key: Key) -> bool {
        self.0 & Keys::of(key).0 != 0
    }

    /// The keys a hypothesis holds in play: the key established and its local tonics, none while the opening is unsettled.
    pub fn in_play(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let play = heard.keys_in_play(hypothesis).map(|keys| keys.play).filter(|play| !play.opening);
        let keys = play.into_iter().flat_map(|play| play.locals.keys().chain([play.established]));
        keys.fold(Keys::default(), |found, key| found.with(Keys::of(key)))
    }

    /// The keys a hypothesis holds as a key area in itself, and not only as the goal of an applied chord (decision 17): the
    /// key established, a local tonic that came in by a sign other than an applied chord, or one in which a cadence is open.
    pub fn areas_of(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let Some(keys) = heard.keys_in_play(hypothesis) else { return Keys::default() };
        let play = keys.play;
        let established = if play.opening { Keys::default() } else { Keys::of(play.established) };
        let locals = play.locals.each().filter_map(|(local, stage)| {
            let is_area = stage == Tonicized::No || play.cadence_open;
            local.filter(|_| is_area)
        });
        locals.fold(established, |found, key| found.with(Keys::of(key)))
    }

    pub fn keys(self) -> impl Iterator<Item = Key> {
        let mut mask = self.0;
        std::iter::from_fn(move || {
            let index = (mask != 0).then(|| mask.trailing_zeros() as i32)?;
            mask &= mask - 1;
            let mode = if index % 2 == 1 { Mode::Minor } else { Mode::Major };
            Some(Key::new(index / 2 + Keys::LOWEST_TONIC, mode))
        })
    }

    pub fn filter(self, keep: impl Fn(Key) -> bool) -> Keys {
        self.keys().filter(|&key| keep(key)).fold(Keys::default(), |set, key| set.with(Keys::of(key)))
    }
}
