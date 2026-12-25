//! A key given up (docs/design/listener-state.md, "A key given up"). A cadence confirms its key only in the histories
//! whose own chords make the cadence, and the others would go on with the key before for good. So what the notes show of a
//! cadence is heard by every history, as a sign at the opening is (`opening`): after a cadence whose tonic the notes state,
//! the music goes on either in a key held or in the key of the cadence (`rules::key::given_up`), and a key it leaves is
//! given up by every history that held it.
//!
//! The home key, the key a sign first settled the opening on, is not given up so: another key's tonic "is still heard in
//! relation to the home tonic" (Caplin 2024, p. 121, note 198). Where each history has heard another key confirmed, none
//! holds it any longer; it may come back then without a new cadence, as may the key that left last.

use super::opening::Stated;
use super::state::ListenerState;
use super::trace;
use crate::engine::decision::Kept;
use crate::memory::key::key_set::KeySet;
use crate::memory::key::left_behind::Established;
use crate::memory::key::play::{KeyPlay, Locals};
use crate::rules::key::given_up::{KeysLeft, stays_in};
use crate::rules::key::left_behind::ChordsStated;
use crate::rules::key::opening::{has_as_degree, opening_tonic, states_tonic};
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// The keys that what every history has heard bears on.
#[derive(Debug, Default)]
pub struct KeysHeard {
    /// The keys that signs settled the opening reading on, the home key first.
    pub settled: Vec<Key>,
    is_first_sign_borne_out: bool,
    is_dominant_again: bool,
    is_home_open: bool,
    /// The key of the last cadence, while the music has not shown whether it stays in a key held.
    cadence: Option<Key>,
    /// The keys that no history holds established any longer, as they left last.
    left: KeySet,
    /// The keys held established as the slice heard last began, and the cadence that arrived there.
    pub established: Established,
}

impl KeysHeard {
    /// Holds beside the key X that the first sign settled the opening on a second key K, whose own dominant and tonic follow
    /// before any cadence in X, where X's tonic is a chord of K: the first sign is then as well heard as an applied chord
    /// and its goal in K. Each history that hears K's tonic goes on both in X and in K.
    pub fn reopen<K: Copy>(&mut self, stated: &mut Kept<Stated, K>, (slices, index): (&[Slice], usize)) {
        let [sign] = self.settled[..] else {
            self.is_first_sign_borne_out |= !self.settled.is_empty();
            return;
        };
        let is_settling = stated.iter().any(|((_, (_, before)), _)| before.opening);
        if self.is_first_sign_borne_out || is_settling {
            return;
        }
        let arrivals = || {
            stated.iter().map(|((_, (state, _)), _)| state).filter(|state| {
                state.play.established == sign
                    && state.members_heard & 0b11 == 0b11
                    && state.awaited.is_some_and(|lead| lead.goal == state.chord.root)
            })
        };
        let slice = &slices[index];
        let chords = ChordsStated::by(&slice.notes);
        self.is_dominant_again |= chords.lead_to(sign.tonic);
        let opened = opening_tonic(&slices[..=index]).is_some_and(|key| key.tonic == sign.tonic);
        self.is_first_sign_borne_out = opened || self.is_dominant_again && chords.have_tonic(sign.tonic);
        if self.is_first_sign_borne_out {
            return;
        }
        let second = arrivals().find_map(|state| {
            let key = state.play.locals.keys().find(|key| key.tonic == state.chord.root)?;
            (has_as_degree(key, sign) && states_tonic(state.chord, slice, false)).then_some(key)
        });
        let Some(second) = second else { return };
        let added: Vec<(Stated, K)> = stated
            .iter()
            .filter(|((_, (state, _)), _)| state.play.established == sign && state.chord.root == second.tonic)
            .map(|&((hypothesis, (state, before)), why)| {
                let play = KeyPlay {
                    established: second,
                    locals: Locals::none(),
                    cadence_open: false,
                    ..state.play
                };
                ((hypothesis, (ListenerState { play, ..state }, before)), why)
            })
            .collect();
        added.into_iter().for_each(|(item, why)| stated.add(item, why));
        self.settled.push(second);
        self.is_home_open = true;
    }

    /// Has every history give up the keys that the music leaves at slice `index` for the key of the last cadence, then
    /// hears a cadence that arrives there.
    pub fn give_up<K>(&mut self, stated: &mut [(Stated, K)], (slices, index): (&[Slice], usize)) {
        let established = keys_established(stated).collect();
        self.return_to_opening_tonic(stated, (slices, index));
        if let Some(cadence) = self.cadence {
            let others = keys_established(stated).filter(|key| key.tonic != cadence.tonic);
            let others: Vec<Key> = others.collect::<KeySet>().iter().collect();
            let stays = |&key: &Key| stays_in(key, cadence, (slices, index));
            if self.is_home_open && self.settled.len() == 2 {
                let held: Vec<Key> = keys_established(stated).collect::<KeySet>().iter().collect();
                self.settled.retain(|key| held.iter().any(|h| h.tonic == key.tonic));
            }
            let is_home = |key: Key| {
                !(self.is_home_open && self.settled.len() == 2)
                    && self.settled.first().is_some_and(|home| home.tonic == key.tonic)
            };
            let away: Vec<Key> = others.iter().copied().filter(|&key| !is_home(key)).collect();
            if let Some(left) = KeysLeft::at(&away, cadence, (slices, index)) {
                trace::given_up(index, &left);
                for ((_, (state, _)), _) in stated.iter_mut() {
                    state.play = state.play.giving_up(&left);
                }
            }
            if others.iter().any(stays) {
                self.cadence = None;
            }
        }
        self.note_left(stated);
        let arriving = cadence_arriving(stated, &slices[index]);
        self.cadence = arriving.or(self.cadence);
        self.established = Established { keys: established, cadence: arriving };
    }

    /// Has every history that holds a key which a sign settled the opening on go on in the key whose tonic opened the music,
    /// where the two were settled together (`opening`) and the music returns to the latter at slice `index`
    /// (`KeysLeft::for_opening_tonic`). Once no history holds the latter, nothing is left to return to.
    fn return_to_opening_tonic<K>(&mut self, stated: &mut [(Stated, K)], at: (&[Slice], usize)) {
        if self.settled.len() < 2 {
            return;
        }
        let opened = opening_tonic(&at.0[..=at.1]).filter(|key| self.settled.contains(key));
        let Some(opened) = opened else { return };
        if !keys_established(stated).any(|key| key.tonic == opened.tonic) {
            self.settled.retain(|&key| key != opened);
        } else if let Some(left) = KeysLeft::for_opening_tonic(&self.settled, opened, at) {
            trace::given_up(at.1, &left);
            stated.iter_mut().for_each(|((_, (state, _)), _)| state.play = state.play.giving_up(&left));
            self.settled.retain(|&key| !left.keys().iter().any(|given_up| given_up == key));
        }
    }

    /// Records the keys that no history holds established any longer after the slice, whether given up here or dropped as
    /// a cadence confirmed another in each history, and tells every history which may come back: those that left last, and
    /// the home key.
    fn note_left<K>(&mut self, stated: &mut [(Stated, K)]) {
        let held: KeySet = keys_established(stated).collect();
        let is_held = |key: Key| held.iter().any(|held| held.tonic == key.tonic);
        let before = stated.iter().map(|((_, (_, before)), _)| before);
        let held_before: KeySet = before.filter(|play| !play.opening).map(|play| play.established).collect();
        let left: KeySet = held_before.iter().filter(|&key| !is_held(key)).collect();
        if !left.is_empty() {
            self.left = left;
        }
        let home = self.settled.first().copied().filter(|&home| !is_held(home));
        let given_up = home.map_or(self.left, |home| self.left.union(KeySet::one(home)));
        for ((_, (state, _)), _) in stated.iter_mut() {
            state.play.given_up = given_up;
        }
    }
}

/// Returns the keys that histories hold established, each as often as one holds it.
fn keys_established<K>(stated: &[(Stated, K)]) -> impl Iterator<Item = Key> + '_ {
    let plays = stated.iter().map(|((_, (state, _)), _)| state.play);
    plays.filter(|play| !play.opening).map(|play| play.established)
}

/// Returns the key in play in which a history hears a cadence arrive at the slice, its tonic stated by the notes. The notes
/// state one tonic, so histories that hear a cadence there differ at most in the mode of its key.
fn cadence_arriving<K>(stated: &[(Stated, K)], slice: &Slice) -> Option<Key> {
    let arriving = stated.iter().filter_map(|((_, (state, before)), _)| {
        let arrives = state.play.cadence_open && !before.cadence_open && !state.play.opening;
        state.play.in_play().filter(|_| arrives && states_tonic(state.chord, slice, true))
    });
    arriving.collect::<KeySet>().iter().next()
}
