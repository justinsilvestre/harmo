//! A record of what the search did with everything it proposed at a slice (`Config::record_holding`), so that
//! tests can check its design: nothing dropped but by a named test or by merging into a history that leaves the
//! same state, and no survival decided by score.
//!
//! Each reading proposed for a new segment meets each hypothesis held (an exit) once, and each such meeting ends
//! in one outcome; so does each hypothesis proposed after the parents are chosen.

pub mod listener;
pub mod properties;

use crate::engine::model::ChordSegment;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::evidence::RuledOut;
use crate::engine::search::exits::{Exits, Predecessor, begins_again};
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::Opening;
use std::collections::{BTreeMap, HashMap};

/// The most cases of each outcome that breaks the design described per slice.
const DESCRIBED: usize = 3;

/// What became of a reading proposed after a held hypothesis, or of a hypothesis proposed at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// The reading opens a new segment after the hypothesis.
    Opened,
    /// The reading opens after another hypothesis that leaves the same state.
    Merged,
    /// The reading would restate the hypothesis's last segment, or begin again the chord it holds
    /// (`exits::begins_again`); the segment goes on instead.
    Restated,
    /// An admission hook does not let the reading open after the key the hypothesis holds.
    NotAdmitted,
    /// No sign in the notes brings the reading's key into play after the hypothesis.
    NoSign,
    /// A note outside the chord of the hypothesis owes a resolution within it, so that chord does not give way
    /// (`unresolved::ends_resolved`).
    Unresolved,
    /// The chord of the hypothesis is kept through another chord the notes state, which has not reached the end
    /// that settles it as embellishing that chord (`change::unsettled_at_opening`).
    ChangeUnsettled,
    /// The reading opens after another hypothesis whose state differs in what the search's own tests read later:
    /// the keys in play, or what the test of a new chord's entry reads.
    MergedApart,
    /// The hypothesis proposed is held.
    Kept,
    /// The notes contradict the chord of the hypothesis proposed.
    Contradicted,
    /// The hypothesis proposed opens a new chord where the notes do not point away from the chord held
    /// (principle 1 of the design).
    NoChordEntry,
    /// Before any key is settled, a note outside the scale of the hypothesis's opening key rules it out.
    OutsideOpeningScale,
    /// A sign settled the opening reading on another key, so the hypothesis's opening key leaves play.
    OpeningSharpened,
    /// The hypothesis proposed leaves the state of another that is held, and is kept as one of its pasts.
    MergedState,
    /// The hypothesis proposed names its chord, where it opens, in a key in play neither before it nor after it
    /// (`search::listener::keys`).
    KeyOutOfPlay,
    /// The counts of what became of the hypotheses proposed do not add up to how many were proposed: some left
    /// by no test the record knows.
    Unaccounted,
    /// The record counts the parents of a new reading otherwise than the search chose them: the record is wrong.
    RecordDisagrees,
}

impl Outcome {
    /// Reports whether the outcome drops a hearing other than by a named test or a merge into the same state.
    pub fn breaks_design(self) -> bool {
        use Outcome::*;
        matches!(self, MergedApart | RecordDisagrees | Unaccounted)
    }
}

/// What the search did at one slice with everything it proposed.
#[derive(Clone, Debug, Default)]
pub struct SliceAudit {
    pub slice: usize,
    /// How often each outcome came about.
    pub outcomes: BTreeMap<Outcome, usize>,
    /// The first few cases of each outcome that breaks the design, described.
    pub described: Vec<String>,
    /// What the search did with the hypotheses that came through the tests of evidence.
    pub listener: Option<listener::ListenerRecord>,
}

impl SliceAudit {
    pub fn new(slice: usize) -> SliceAudit {
        SliceAudit { slice, ..SliceAudit::default() }
    }

    /// Counts an outcome `count` times, describing it if it breaks the design.
    pub fn add(&mut self, outcome: Outcome, count: usize, describe: impl FnOnce() -> String) {
        if count == 0 {
            return;
        }
        let seen = self.outcomes.entry(outcome).or_default();
        if outcome.breaks_design() && *seen < DESCRIBED {
            self.described.push(format!("slice {}: {outcome:?}: {}", self.slice, describe()));
        }
        *seen += count;
    }
}

/// The search's view of one slice, as the record reads it.
pub struct View<'a> {
    pub exits: &'a Exits,
    pub moment: &'a Moment<'a>,
    pub rules: &'a RuleSet,
}

impl View<'_> {
    /// Records the outcome of the reading `opening` after each exit, given the parents the search chose for it.
    pub fn record_opening(
        &self,
        audit: &mut SliceAudit,
        (opening, opened): (&Opening, &ChordSegment),
        parents: &[(Predecessor, Vec<KeyHypothesisId>)],
    ) {
        let outcomes: Vec<Option<Outcome>> =
            (0..self.exits.keys.len()).map(|p| self.tested(p, opening)).collect();
        let open = outcomes.iter().filter(|outcome| outcome.is_none()).count();
        for (p, outcome) in outcomes.iter().enumerate() {
            if let Some(outcome) = outcome {
                audit.add(*outcome, 1, || self.describe(p, opening));
            }
        }
        let merged: usize = parents.iter().map(|(_, merged)| merged.len()).sum();
        audit.add(Outcome::Opened, parents.len(), String::new);
        audit.add(Outcome::Merged, merged, String::new);
        let counted = parents.len() + merged;
        audit.add(Outcome::RecordDisagrees, usize::from(counted != open), || {
            format!("{} parents and merged, {} exits open to {}", counted, open, self.reading(opening))
        });
        self.record_merged_apart(audit, (opening, opened), parents);
    }

    /// Returns the outcome of a named test for the reading after an exit, or `None` where the reading may open
    /// after it.
    pub(crate) fn tested(&self, p: usize, opening: &Opening) -> Option<Outcome> {
        let exit = &self.exits.keys[p];
        if !self.exits.admits(p, &opening.reading, self.rules) {
            return Some(Outcome::NotAdmitted);
        }
        if !self.exits.has_sign(p, opening, self.moment) {
            return Some(Outcome::NoSign);
        }
        if begins_again(exit.segment.as_ref(), opening) {
            return Some(Outcome::Restated);
        }
        if self.exits.change_unsettled(p, opening.reading.chord) {
            return Some(Outcome::ChangeUnsettled);
        }
        (!self.exits.rehears(p) && !self.exits.ends_resolved(p, self.moment, opening.reading.chord))
            .then_some(Outcome::Unresolved)
    }

    /// Counts each merged history whose state differs from its parent's in what the search's own tests read later.
    fn record_merged_apart(
        &self,
        audit: &mut SliceAudit,
        (opening, opened): (&Opening, &ChordSegment),
        parents: &[(Predecessor, Vec<KeyHypothesisId>)],
    ) {
        let positions: HashMap<KeyHypothesisId, usize> =
            self.exits.keys.iter().enumerate().map(|(p, exit)| (exit.hypothesis, p)).collect();
        for (parent, merged) in parents {
            let tested = self.tested_state(parent.exit, (opening, opened));
            for member in merged {
                let p = positions[member];
                let state = self.tested_state(p, (opening, opened));
                audit.add(Outcome::MergedApart, usize::from(state != tested), || {
                    format!(
                        "{} merged into {}, leaving {state:?} against {tested:?}",
                        self.describe(p, opening),
                        self.describe(parent.exit, opening)
                    )
                });
            }
        }
    }

    /// Returns what the search's own tests read later of the state an exit leaves once the reading opens after it
    /// and is remembered: the tests of entry read the key held and the keys in play (`Exits::has_sign`,
    /// `search::listener::keys`), and the test of a new chord's entry, made on the history held for a state, reads
    /// the chord before (`search::listener::chord::entry_read`). The admission hooks read only the key held, which
    /// the reading's own key fixes.
    fn tested_state(
        &self,
        p: usize,
        (opening, opened): (&Opening, &ChordSegment),
    ) -> impl PartialEq + std::fmt::Debug {
        let state = self.exits.listener_state_after(p, opening, opened, self.moment);
        let entry = self.exits.entries_read(self.moment)[p];
        (state.map(|state| state.play), entry)
    }

    fn describe(&self, p: usize, opening: &Opening) -> String {
        let exit = &self.exits.keys[p];
        let held = exit.memory.map(|m| m.held.key.name()).unwrap_or_default();
        let last = exit.segment.map(|s| s.label().figure()).unwrap_or_default();
        format!("{} after {last} in {held} (hypothesis {})", self.reading(opening), exit.hypothesis.0)
    }

    fn reading(&self, opening: &Opening) -> String {
        let r = opening.reading;
        format!("{:?} in {}", r.chord, r.function.key.name())
    }
}

/// Records what became of the hypotheses proposed at a slice: those the tests ruled out, and, of the `held` that
/// came through them, those the listener state merged or ruled out.
pub fn record_held(audit: &mut SliceAudit, pending: &Pending, ruled: RuledOut, held: usize) {
    audit.add(Outcome::Contradicted, ruled.contradicted, String::new);
    audit.add(Outcome::NoChordEntry, ruled.no_chord_entry, String::new);
    let listener = audit.listener.as_ref().map(|r| (r.ruled, r.merged(), r.proposed));
    if let Some((opening, merged, _)) = listener {
        audit.add(Outcome::OutsideOpeningScale, opening.by_scale, String::new);
        audit.add(Outcome::OpeningSharpened, opening.by_sign, String::new);
        audit.add(Outcome::MergedState, merged, String::new);
        audit.add(Outcome::KeyOutOfPlay, opening.by_key, String::new);
    }
    let through = ruled.contradicted + ruled.no_chord_entry + listener.map_or(held, |l| l.2);
    let proposed = pending.key.hypotheses.len();
    audit.add(Outcome::Unaccounted, proposed.abs_diff(through), || {
        format!("{proposed} proposed, {through} accounted for by the tests of evidence")
    });
    if let Some((opening, merged, from_evidence)) = listener {
        let accounted =
            (opening.by_scale + opening.by_sign + opening.by_key + merged + held) - opening.named_anew;
        audit.add(Outcome::Unaccounted, from_evidence.abs_diff(accounted), || {
            format!("{from_evidence} came to the listener state, {accounted} accounted for")
        });
    }
    audit.add(Outcome::Kept, held, String::new);
}
