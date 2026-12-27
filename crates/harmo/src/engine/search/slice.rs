//! What the search decides at one slice, from the interpretations stored at the slice before and the notes. The search
//! calls it once for each slice, stores what it keeps and lets the rest go. An explanation calls the same step again
//! (`again`), so the reasons it tells are those that the search went by (docs/design/explanations.md).

use super::audit::listener::ListenerRecord;
use super::decisions::{DropReason, Dropped};
use super::exits::Exits;
use super::listener::given_up::KeysHeard;
use super::listener::holding::Holding;
use super::listener::merge::opening_merged;
use super::listener::{self, trace, watch};
use super::pending::{Pending, PendingKeyHypothesis};
use super::proposals::{Opening, Proposals};
use super::step::Search;
use super::{Config, evidence};
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::parents::opens::OpensAfter;
use crate::engine::ruleset::RuleSet;
use crate::memory::bass::{BASS_HELD, BassMemory};
use crate::memory::key::left_behind::KeysBehind;
use crate::rules::chord::condition::RuledBy;
use crate::score::slicing::Slice;

/// Takes what a slice decides of the readings it proposes, which is too much for the search to store.
pub trait Observer {
    /// Takes after which exits (`Exits::keys`) a new reading opens and why, and why it doesn't after the others.
    fn opening(&mut self, opening: &Opening, decided: OpensAfter);
    /// Takes everything proposed at the slice, once every opening is decided, in the order of `Proposals::openings`.
    fn proposed(&mut self, proposals: Proposals, exits: Exits);
}

impl<O: Observer> Observer for Option<O> {
    fn opening(&mut self, opening: &Opening, decided: OpensAfter) {
        if let Some(observer) = self {
            observer.opening(opening, decided);
        }
    }

    fn proposed(&mut self, proposals: Proposals, exits: Exits) {
        if let Some(observer) = self {
            observer.proposed(proposals, exits);
        }
    }
}

/// What a slice led to.
pub struct SliceHeard {
    /// Every interpretation proposed.
    pub pending: Pending,
    /// The interpretations that the notes rule out by their chords.
    pub by_chord: Vec<(PendingKeyHypothesis, RuledBy)>,
    /// The interpretations held, and those dropped by their keys.
    pub holding: Holding,
    /// The keys that what every history has heard bears on.
    pub keys_heard: KeysHeard,
    pub keys_behind: KeysBehind,
}

impl SliceHeard {
    /// Returns the interpretations dropped, each with the reason that the step dropping it gave.
    pub fn dropped(&self) -> Vec<Dropped> {
        let Holding { by_opening, by_key, .. } = &self.holding;
        let by_chord = self.by_chord.iter().map(|(h, why)| (h, DropReason::Chord(*why)));
        let by_opening = by_opening.iter().map(|((h, _), why)| (h, DropReason::Opening(*why)));
        let by_key = by_key.iter().map(|((h, _), why)| (h, DropReason::Key(*why)));
        let dropped = |(hypothesis, why): (&PendingKeyHypothesis, DropReason)| {
            let segment = self.pending.segment(hypothesis);
            Dropped {
                parent: hypothesis.parent,
                merged: opening_merged(&self.pending, hypothesis).into(),
                reading: segment.label(),
                start: segment.heard.start as usize,
                why,
            }
        };
        by_chord.chain(by_opening).chain(by_key).map(dropped).collect()
    }
}

/// Returns the bass that the listener holds at a slice.
pub fn bass_at(layers: &Layers, (slices, index): (&[Slice], usize), rules: &RuleSet) -> BassMemory {
    let before = index.checked_sub(1).map(|before| &layers.bass[before]);
    BassMemory::after(before, slices, index, rules.memory.of(&BASS_HELD))
}

impl Search<'_> {
    /// Hears the moment's slice after the interpretations stored at the slice before. Of the layers it reads only what
    /// was stored by then and the bass at the slice. It goes by nothing that the search doesn't store, so the slice heard
    /// again gives the same.
    pub fn hear(&mut self, moment: &Moment, observer: &mut impl Observer) -> SliceHeard {
        let &Moment { slices, index, layers } = moment;
        let before = index.checked_sub(1);
        let held = before.and_then(|before| layers.key.ranking(before));
        let held: Vec<KeyHypothesisId> = held.map(|held| held.iter().collect()).unwrap_or_default();
        let mut keys_heard = before.map(|before| layers.keys_heard[before].clone()).unwrap_or_default();
        let mut pending = self.step(moment, &held, observer);
        let ruled = listener::chord::hear_all(&mut pending, moment);
        let mut decided = evidence::hold_by_evidence(&mut pending, moment, &ruled);
        let left_out = decided.left_out.iter().map(|(h, by)| (h, format!("ruled: {}", by.ruled().name())));
        watch::dropped(&pending, moment, left_out);
        trace::contradicted(&pending, moment, &decided);
        let Config { listener_order: order, .. } = *self.config;
        let record: Option<&mut ListenerRecord> =
            self.audit.as_mut().map(|audit| audit.listener.insert(Default::default()));
        order.apply(decided.kept.as_mut_slice(), index);
        let holding = listener::hold(&pending, moment, (decided.kept, &mut keys_heard), (record, order));
        let behind = before.map(|before| layers.keys_behind[before]).unwrap_or_default();
        let keys_behind = behind.after(&slices[index], &keys_heard.established);
        SliceHeard { pending, by_chord: decided.left_out, holding, keys_heard, keys_behind }
    }
}
