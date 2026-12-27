//! The key at the opening (docs/design/listener-state.md, "The key at the opening"): while no sign has settled a
//! history's key, a note outside the key's scale rules it out (`rules::key::opening`), unless the music opened on the
//! key's tonic, and a sign of one key settles the opening reading on it, so that the other opening keys heard over the
//! same chords leave play.

use super::state::{ListenerState, Memories};
use crate::engine::decision::{Decided, Kept, Passed, Reason, found, stops};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::KeyPlay;
use crate::memory::key::play::by_all::{SettledForAll, SettledWith};
use crate::memory::key::play::change::Change;
use crate::rules::grounds::{ChordHeld, HeardNote};
use crate::rules::key::opening::{has_as_degree, note_outside, opening_tonic, rules_out_at};
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// A proposed hypothesis with its listener state and the keys in play at the slice before.
pub type Stated = (PendingKeyHypothesis, (ListenerState, KeyPlay));

/// How many opening readings were ruled out at a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuledOut {
    /// By a note outside the key's scale.
    pub by_scale: usize,
    /// By a sign settling another key over the same chords.
    pub by_sign: usize,
    /// Whether the scale test was set aside because it would have ruled out every hypothesis.
    pub undone: bool,
    /// By naming the chord in a key out of play (`keys`).
    pub by_key: usize,
    /// Added, naming a chord anew in a key it brings into play (`answers::name_in_keys_brought_in`).
    pub named_anew: usize,
}

impl RuledOut {
    /// Counts what the opening key ruled out, given whether the scale test was set aside.
    pub fn by_opening(left_out: &[(Stated, OutOfOpening)], undone: bool) -> RuledOut {
        let by_scale =
            left_out.iter().filter(|(_, why)| matches!(why, OutOfOpening::OutsideScale(..))).count();
        RuledOut { by_scale, by_sign: left_out.len() - by_scale, undone, ..RuledOut::default() }
    }
}

/// Why a hypothesis goes on by its opening key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InOpening {
    /// A sign has settled the key it holds.
    Settled,
    /// The scale of its opening key holds the notes of the slice.
    ScaleHolds,
    /// The music opened on the tonic of its opening key, so that a note outside the scale does not rule the key out.
    OpenedOnTonic,
    /// The notes would rule out the key of every hypothesis, so the scale test is set aside.
    NoScaleHolds,
    /// A unit test switched off the test that ruled the key out.
    #[cfg(test)]
    SwitchedOff,
}

impl Passed for InOpening {
    #[cfg(test)]
    const SWITCHED_OFF: InOpening = InOpening::SwitchedOff;
}

/// Why a hypothesis is dropped by its opening key, which is given with the reason: the chord may be named in another key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfOpening {
    /// The note given, of the slice, lies outside the key's scale.
    OutsideScale(HeardNote, Key),
    /// A sign settled the opening reading on other keys, of which this is the first.
    SettledElsewhere(SettledForAll, Key),
}

impl Reason for OutOfOpening {
    fn rule(&self) -> &'static str {
        match self {
            OutOfOpening::OutsideScale(..) => "opening.scale",
            OutOfOpening::SettledElsewhere(..) => "opening.settled",
        }
    }
}

/// The tests of the opening readings at a slice.
pub struct OpeningTests<'a> {
    slices: &'a [Slice],
    index: usize,
    /// The keys that signs have settled the opening reading on, up to the slice.
    settled: &'a [SettledForAll],
    /// Whether the notes would rule out the key of every hypothesis.
    pub set_aside: bool,
}

impl<'a> OpeningTests<'a> {
    /// Returns the tests to make of the hypotheses stated at a slice, given the keys that signs have settled the opening
    /// reading on so far, to which it adds those settled at the slice. Where the notes would rule out every hypothesis,
    /// the scale test is set aside, as the elimination model undoes such a step (Temperley 2001, p. 169). A sign is
    /// heard in the notes, not in one history: once a history's key is settled, every opening reading of that key is
    /// settled with it, and the opening readings of other keys leave play, but for that of the key on whose tonic the
    /// music opened, where it stays beside the keys settled (`stays_beside`): it is settled with them, as the last.
    /// `sign_heard` gives the sign by which a hypothesis settled its key.
    pub fn at<K>(
        stated: &Kept<Stated, K>,
        (slices, index): (&'a [Slice], usize),
        settled: &'a mut Vec<SettledForAll>,
        mut sign_heard: impl FnMut(&Stated) -> SettledWith,
    ) -> OpeningTests<'a> {
        let plays = || stated.iter().map(|((_, (state, before)), _)| (state.play, before));
        let fits = |play: KeyPlay| !play.opening || !rules_out_at(play.established, slices, index);
        let set_aside = !stated.is_empty() && !plays().any(|(play, _)| fits(play));
        let at = index as u32;
        for (stated, _) in stated.iter() {
            let (_, (state, before)) = stated;
            let key = state.play.established;
            let settles = before.opening && !state.play.opening;
            if settles && !settled.iter().any(|settled| settled.key == key) {
                settled.push(SettledForAll { key, at, with: sign_heard(stated) });
            }
        }
        let is_open = |key: Key| plays().any(|(play, _)| play.opening && play.established == key);
        let opened = opening_tonic(&slices[..=index]).filter(|&key| is_open(key));
        if let Some(opened) = opened.filter(|&key| stays_beside(key, settled)) {
            settled.push(SettledForAll { key: opened, at, with: SettledWith::OpeningTonic });
        }
        OpeningTests { slices, index, settled, set_aside }
    }

    /// Drops the opening readings that the slice's notes or a sign of another key rule out, and marks those kept whose
    /// key is settled as opening readings no longer.
    pub fn rule_out<K>(&self, stated: Kept<Stated, K>) -> Decided<Stated, (K, InOpening), OutOfOpening> {
        let mut decided = stated.then(|s| self.test(&s.1.0.play), None);
        for ((_, (state, before)), _) in decided.kept.as_mut_slice() {
            for play in [&mut state.play, before] {
                if self.is_settled(play.established) {
                    *play = play.settled_with_all();
                }
            }
        }
        decided
    }

    /// Returns every reason that drops a hypothesis by its opening key, in the order in which `rule_out` tests for them.
    #[cfg(test)]
    pub fn all_dropping(&self, (_, (state, _)): &Stated) -> Vec<OutOfOpening> {
        let play = &state.play;
        self.scale_holds(play).err().into_iter().chain(self.is_not_settled_elsewhere(play).err()).collect()
    }

    fn test(&self, play: &KeyPlay) -> Result<InOpening, OutOfOpening> {
        let why = self.scale_holds(play)?;
        self.is_not_settled_elsewhere(play)?;
        Ok(why)
    }

    fn scale_holds(&self, play: &KeyPlay) -> Result<InOpening, OutOfOpening> {
        if !play.opening {
            return Ok(InOpening::Settled);
        }
        if self.set_aside {
            return Ok(InOpening::NoScaleHolds);
        }
        let Some(outside) = note_outside(play.established, self.slices, self.index) else {
            return Ok(InOpening::ScaleHolds);
        };
        let opened = opening_tonic(&self.slices[..=self.index]) == Some(play.established);
        let opened = opened.then_some(InOpening::OpenedOnTonic);
        found(opened, || OutOfOpening::OutsideScale(outside, play.established))
    }

    fn is_not_settled_elsewhere(&self, play: &KeyPlay) -> Result<(), OutOfOpening> {
        let is_out = play.opening && !self.is_settled(play.established);
        let elsewhere = self.settled.first().filter(|_| is_out);
        stops(elsewhere.map(|&settled| OutOfOpening::SettledElsewhere(settled, play.established)))
    }

    fn is_settled(&self, key: Key) -> bool {
        self.settled.iter().any(|settled| settled.key == key)
    }
}

/// Returns the sign by which a hypothesis settled the opening reading at the slice, with the chord in which it heard it.
pub fn sign_heard(
    pending: &Pending,
    memories: &mut Memories,
    hypothesis: &PendingKeyHypothesis,
) -> SettledWith {
    let heeded = memories.heeded(pending, hypothesis);
    let mut changes = heeded.each.iter().flat_map(|(_, _, changes)| changes);
    let settled = changes.find_map(|change| match *change {
        Change::Settled { by, .. } => Some(by),
        _ => None,
    });
    let by = settled.expect("a key is settled only by a sign");
    SettledWith::Sign {
        by,
        after: hypothesis.parent,
        chord: ChordHeld::of(&pending.segment(hypothesis).heard),
    }
}

/// Reports whether the key on whose tonic the music opened stays beside the keys that signs settled: it has the tonic of
/// each as one of its chords, so that the sign is as well heard as an applied chord and its goal within it.
fn stays_beside(opened: Key, settled: &[SettledForAll]) -> bool {
    !settled.is_empty() && settled.iter().all(|settled| has_as_degree(opened, settled.key))
}
