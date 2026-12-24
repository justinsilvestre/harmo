//! How the music goes on, by the report point, after a chord that opens at a moment in a reading offered there: what the
//! cadence detector reads of a cadence arriving on that chord.
//!
//! A state held at the moment's slice stores the music up to it, so what follows is read along the ways on from it
//! (`OfferPool::next_of`). There are thousands within two bars, and one that goes anywhere can nearly always be found, so
//! not every way on tells of the cadence. What follows an arrival is the same for every listener in what the notes state,
//! though each may name it in another key, so a way on counts only through readings that are offered in their turn at the
//! moments it passes: those that the notes heard by the report point bear out and that cost no more than the listener
//! would accept (`holders::offered_given`).
//!
//! Along those ways on, three things tell:
//! - how long the chord of the arrival lasts under the name it is offered under, as long as any of them holds it: a
//!   cadence arrives "where the final harmony ... first appears" (Caplin 2024, p. 31), but a broken chord, or a melody
//!   that closes "somewhat after", is known only as the chord sounds on;
//! - the first tonic to which another chord's tones, held over an arrival's tonic bass, resolve;
//! - for a dominant, the tonic or submediant that ends its harmony. A dominant "must be experienced as the final event
//!   of a larger group" to make a half cadence (p. 102). The detector decides from the notes whether the chord after it
//!   does away with that (`readers::cadence::half`).

use crate::engine::fast_hash::FastHashSet;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offer::pool::futures::Link;
use crate::offers::offered::holders::offered_given;
use crate::readers::cadence::chords::{dominant, is_root_triad, submediant};
use crate::readers::cadence::standing::prolongs_dominant;
use crate::theory::chord::Quality;
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::sync::Arc;

/// The states that hold one chord from the slice where it opens.
type Opening = (usize, Vec<KeyHypothesisId>);

/// The ways on from the moment heard, up to the slice `until`.
struct Ahead<'a> {
    heard: &'a Heard<'a>,
    pool: &'a OfferPool,
    config: &'a OfferConfig,
    until: usize,
}

/// Returns the segments from the one that opens at the moment heard in the reading of `giver`, a hypothesis of `pool`,
/// along each way on that tells of a cadence there, by `lag` quarter notes after the moment: first the chord alone, as
/// long as it is heard, then the chord with each that tells after it. `previous` is the segment before it.
pub fn ways_on(
    (heard, pool, config): (&Heard, &OfferPool, &OfferConfig),
    (giver, previous): (KeyHypothesisId, Option<&KeySegment>),
    lag: f64,
) -> Vec<Vec<KeySegment>> {
    let now = heard.now();
    let ahead = Ahead { heard, pool, config, until: lagged_slice(heard.slices(), now, lag) };
    let (arrival, after) = ahead.heard_out((now, vec![giver]));
    let mut telling: Vec<KeySegment> = Vec::new();
    let key = arrival.function.key;
    if arrival.heard.bass_tpc() == key.tonic && arrival.heard.chord.root != key.tonic {
        let resolves = |s: &KeySegment| s.function.key == key && is_root_triad(s, key.tonic);
        let resolutions = ahead.openings(after, resolves);
        telling.extend(resolutions.into_iter().min_by_key(|segment| segment.heard.start));
    }
    // The key whose dominant the arrival is: its own, or the one that the chord before it was still heard in.
    let applied = previous.map(|s| s.function).filter(|function| function.tonicized.is_some());
    let of_dominant = |key: &Key| arrival.heard.chord.root == dominant(*key);
    if let Some(key) = [Some(key), applied.map(|f| f.key)].into_iter().flatten().find(of_dominant) {
        telling.extend(ahead.goals_of_dominant(giver, key));
    }
    let mut ways = vec![vec![arrival]];
    ways.extend(telling.into_iter().map(|segment| vec![arrival, segment]));
    ways
}

impl Ahead<'_> {
    /// Returns the states at slice `at` that follow `states` through a reading offered there, each with whether it goes
    /// on with the chord held before it.
    fn after(&self, states: &[KeyHypothesisId], at: usize) -> Vec<(KeyHypothesisId, bool)> {
        let given = givers_at(self.heard, at, self.config);
        let mut found: Vec<(KeyHypothesisId, bool)> = Vec::new();
        for &before in states {
            for (after, link) in self.pool.next_of(before) {
                let goes_on = match link {
                    Link::Extends => true,
                    Link::Opens => false,
                    Link::Merged => {
                        self.heard.segment(after).heard.chord == self.heard.segment(before).heard.chord
                    }
                };
                if given.contains(&after) && !found.contains(&(after, goes_on)) {
                    found.push((after, goes_on));
                }
            }
        }
        found
    }

    /// Returns the segment of the chord that opens in `states`, as long as any way on holds it under the same name, with
    /// the states that open another chord after it, each with its slice.
    fn heard_out(&self, (from, mut states): Opening) -> (KeySegment, Vec<(usize, KeyHypothesisId)>) {
        let (heard, slices) = (self.heard, self.heard.slices());
        let mut segment = heard.segment(states[0]);
        let label = segment.label();
        let (mut end, mut left) = (from, Vec::new());
        for at in from + 1..=self.until {
            let is_held = |&(state, goes_on): &(KeyHypothesisId, bool)| {
                goes_on && heard.segment(state).label() == label
            };
            let (held, others): (Vec<_>, Vec<_>) = self.after(&states, at).into_iter().partition(is_held);
            left.extend(others.into_iter().map(|(state, _)| (at, state)));
            if held.is_empty() {
                break;
            }
            states = held.into_iter().map(|(state, _)| state).collect();
            end = at;
        }
        segment.heard.start = from as u32;
        segment.heard.duration = slices[end].start + slices[end].duration - slices[from].start;
        (segment, left)
    }

    /// Returns the segments, each heard out, of the chords that `tells` accepts among those that open in the states
    /// given, each with its slice: one for each slice and name.
    fn openings(
        &self,
        opened: Vec<(usize, KeyHypothesisId)>,
        tells: impl Fn(&KeySegment) -> bool,
    ) -> Vec<KeySegment> {
        let mut named: Vec<((usize, Label), Vec<KeyHypothesisId>)> = Vec::new();
        for (at, state) in opened {
            let segment = self.heard.segment(state);
            if !tells(&segment) {
                continue;
            }
            let name = (at, segment.label());
            match named.iter_mut().find(|(other, _)| *other == name) {
                Some((_, states)) => states.push(state),
                None => named.push((name, vec![state])),
            }
        }
        named.into_iter().map(|((at, _), states)| self.heard_out((at, states)).0).collect()
    }

    /// Returns the chords that end the harmony of the dominant of `key`, which opens at the moment in `giver`, on its
    /// tonic or submediant in root position; and, where the dominant is offered in another key, its own seventh chord,
    /// which would show it to be no tonic.
    fn goals_of_dominant(&self, giver: KeyHypothesisId, key: Key) -> Vec<KeySegment> {
        let heard = self.heard;
        let is_offered_in_key = heard.segment(giver).function.key == key;
        let (mut states, mut left) = (vec![giver], Vec::new());
        for at in heard.now() + 1..=self.until {
            let is_held = |&(state, goes_on): &(KeyHypothesisId, bool)| {
                let segment = heard.segment(state);
                prolongs_dominant(&segment, key) || !is_offered_in_key && goes_on
            };
            let (held, others): (Vec<_>, Vec<_>) = self.after(&states, at).into_iter().partition(is_held);
            left.extend(others.into_iter().map(|(state, _)| (at, state)));
            if !is_offered_in_key {
                left.extend(held.iter().filter(|(_, goes_on)| !goes_on).map(|&(state, _)| (at, state)));
            }
            states = held.into_iter().map(|(state, _)| state).collect();
            if states.is_empty() {
                break;
            }
        }
        self.openings(left, |segment| {
            let chord = segment.heard.chord;
            is_root_triad(segment, key.tonic)
                || segment.function.key == key && is_root_triad(segment, submediant(key))
                || !is_offered_in_key
                    && chord.root == dominant(key)
                    && chord.quality == Quality::DominantSeventh
        })
    }
}

/// Returns the hypotheses at slice `at` from which a reading is offered there, heard as far as `heard` is.
fn givers_at(heard: &Heard, at: usize, config: &OfferConfig) -> Arc<FastHashSet<KeyHypothesisId>> {
    let there = heard.moved_to(at);
    heard.shared_pools().givers_at(&there, config, || {
        let pool = OfferPool::for_offers(&there, config);
        let given = pool.map(|pool| offered_given(&there, &pool, config)).unwrap_or_default();
        given.into_iter().flat_map(|(givers, _, _)| givers).collect()
    })
}
