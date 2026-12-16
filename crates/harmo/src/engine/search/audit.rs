//! A record of what the search that holds hypotheses by evidence did with everything it proposed at a slice
//! (`Config::record_holding`), so that tests can check its design: each hearing held once, nothing dropped but by
//! a named test or by merging into a history that leaves the same state, and no survival decided by score.
//!
//! Each reading proposed for a new segment meets each hypothesis held (an exit) once, and each such meeting ends
//! in one outcome; so does each hypothesis proposed after the parents are chosen. The record also fingerprints
//! every hypothesis held after the slice before by what it hears: its last segment, and the state it leaves for
//! each reading proposed at the slice. Two held hypotheses with one fingerprint are one hearing held twice.

pub mod listener;
pub mod properties;

use crate::engine::merged::Merged;
use crate::engine::model::ChordSegment;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::cloud::{UNSETTLED, may_open, opens_unsettled};
use crate::engine::search::evidence::RuledOut;
use crate::engine::search::exits::{Exits, Predecessor, begins_again};
use crate::engine::search::onward::Readers;
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::{Opening, Proposals};
use crate::rules::key::sign::is_borne_out;
use crate::theory::diatonic::is_diatonic;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// The most cases of each outcome that breaks the design described per slice.
const DESCRIBED: usize = 3;

/// What became of a reading proposed after a held hypothesis, or of a hypothesis proposed at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// The reading opens a new segment after the hypothesis.
    Opened,
    /// The reading opens after another hypothesis that leaves the same state.
    Merged,
    /// The reading would restate the hypothesis's last segment, or, in the search that holds a listener state, begin
    /// again the chord it holds (`exits::begins_again`); the segment goes on instead.
    Restated,
    /// An admission hook does not let the reading open after the key the hypothesis holds.
    NotAdmitted,
    /// No sign in the notes brings the reading's key into play after the hypothesis (`Config::key_entry_sign`).
    NoSign,
    /// The hypothesis is a member of an unsettled group that may not open the reading, and another hypothesis
    /// that leaves the same state opens it.
    GroupBarredMerged,
    /// The hypothesis is a member of an unsettled group that may not open the reading, and no hypothesis that
    /// leaves the same state opens it: the group's ranking by score bars it.
    GroupBarred,
    /// The reading opens after another hypothesis whose state differs in what the search's own tests read later:
    /// the key held as admission hooks read it, what the sign of a new key reads, or whether the key is unsettled.
    MergedApart,
    /// The hypothesis proposed is held.
    Kept,
    /// The notes contradict the chord of the hypothesis proposed.
    Contradicted,
    /// The hypothesis proposed opens a new chord where the notes do not point away from the chord held
    /// (`Config::chord_entry`).
    NoChordEntry,
    /// The hypothesis proposed is held beside the beam, at another level of detail, which this search never keeps.
    BesideBeam,
    /// The hypothesis proposed is a member of an unsettled group that opens nothing, left out because unsettled
    /// groups are held as their best-scoring member (`Config::cloud_members_held`).
    Dormant,
    /// The safety stop left the hypothesis proposed out.
    SafetyStopped,
    /// Before any key is settled, a note outside the scale of the hypothesis's opening key rules it out
    /// (`Config::listener_state`).
    OutsideOpeningScale,
    /// A sign settled the opening reading on another key, so the hypothesis's opening key leaves play
    /// (`Config::listener_state`).
    OpeningSharpened,
    /// The hypothesis proposed leaves the state of another that is held, and is kept as one of its pasts
    /// (`Config::listener_state`).
    MergedState,
    /// The hypothesis proposed names its chord, where it opens, in a key in play neither before it nor after it
    /// (`Config::listener_state`, `search::listener::keys`).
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
        matches!(
            self,
            GroupBarred | MergedApart | BesideBeam | Dormant | SafetyStopped | RecordDisagrees | Unaccounted
        )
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
    /// For each hypothesis held after the slice before, a fingerprint of what it hears, sorted.
    pub hearings: Vec<u64>,
    /// The first few hypotheses held after the slice before that hear what an earlier one hears, described.
    pub described_twice: Vec<String>,
    /// What the listener-state search did with the hypotheses that came through the tests of evidence.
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

    /// Returns how many hearings held after the slice before share a fingerprint with an earlier one.
    pub fn held_twice(&self) -> usize {
        self.hearings.windows(2).filter(|pair| pair[0] == pair[1]).count()
    }
}

/// The search's view of one slice, as the record reads it.
pub struct View<'a> {
    pub exits: &'a Exits,
    pub moment: &'a Moment<'a>,
    pub rules: &'a RuleSet,
    /// Whether a reading in another key needs a sign in the notes (`Config::key_entry_sign`).
    pub needs_sign: bool,
    /// Whether the search holds a listener state (`Config::listener_state`), which changes what counts as a sign.
    pub listener: bool,
}

impl View<'_> {
    /// Records the outcome of the reading `opening` after each exit, given the parents the search chose for it.
    pub fn record_opening(
        &self,
        audit: &mut SliceAudit,
        (opening, opened): (&Opening, &ChordSegment),
        parents: &[(Predecessor, Vec<Merged>)],
    ) {
        let chord = opened.chord;
        let readers = Readers::of(self.rules);
        let state = |p: usize| self.exits.state_after(p, opening, chord, (self.moment, &readers));
        let outcomes: Vec<Option<Outcome>> =
            (0..self.exits.keys.len()).map(|p| self.tested(p, opening)).collect();
        let open: Vec<usize> = (0..outcomes.len()).filter(|&p| outcomes[p].is_none()).collect();
        let open_states: HashSet<u64> = open.iter().map(|&p| state(p)).collect();
        let describe = |p: usize| self.describe(p, opening);
        for (p, outcome) in outcomes.iter().enumerate() {
            match outcome {
                Some(Outcome::GroupBarred) if open_states.contains(&state(p)) => {
                    audit.add(Outcome::GroupBarredMerged, 1, || describe(p))
                }
                Some(outcome) => audit.add(*outcome, 1, || describe(p)),
                None => {}
            }
        }
        let merged: usize = parents.iter().map(|(_, merged)| merged.len()).sum();
        audit.add(Outcome::Opened, parents.len(), String::new);
        audit.add(Outcome::Merged, merged, String::new);
        let counted = parents.len() + merged;
        audit.add(Outcome::RecordDisagrees, usize::from(counted != open.len()), || {
            format!("{} parents and merged, {} exits open to {}", counted, open.len(), self.reading(opening))
        });
        self.record_merged_apart(audit, (opening, opened), parents);
    }

    /// Returns the outcome of a named test or of an unsettled group's bar for the reading after an exit, or `None`
    /// where the reading may open after it.
    pub(crate) fn tested(&self, p: usize, opening: &Opening) -> Option<Outcome> {
        let exit = &self.exits.keys[p];
        let admitted = match self.listener {
            true => self.exits.admits_listening(p, &opening.reading, self.rules),
            false => self.exits.admits(p, &opening.reading, self.rules),
        };
        if !admitted {
            return Some(Outcome::NotAdmitted);
        }
        if self.needs_sign && !self.exits.has_sign(p, opening, (self.moment, self.listener)) {
            return Some(Outcome::NoSign);
        }
        if begins_again(exit.segment.as_ref(), opening, self.listener) {
            return Some(Outcome::Restated);
        }
        let marks = self.moment.layers.cloud.get(exit.hypothesis.0 as usize).copied().unwrap_or(0);
        let own = exit.segment.map(|s| s.function.key);
        (!may_open(marks, own, opening.reading.function.key)).then_some(Outcome::GroupBarred)
    }

    /// Counts each merged history whose state differs from its parent's in what the search's own tests read later.
    fn record_merged_apart(
        &self,
        audit: &mut SliceAudit,
        (opening, opened): (&Opening, &ChordSegment),
        parents: &[(Predecessor, Vec<Merged>)],
    ) {
        let positions: HashMap<KeyHypothesisId, usize> =
            self.exits.keys.iter().enumerate().map(|(p, exit)| (exit.hypothesis, p)).collect();
        for (parent, merged) in parents {
            let tested = self.tested_state(parent.exit, (opening, opened));
            for member in merged {
                let p = positions[&member.hypothesis];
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
    /// and is remembered. In the search that holds a listener state, the tests of entry read the key held and the
    /// keys in play (`Exits::has_sign`, `search::listener::keys`), and the test of a new chord's entry, made on the
    /// history held for a state, reads the chord before (`search::listener::chord::entry_read`). Otherwise they read the key before while the
    /// key held is not borne out (the sign of a new key), and whether the key is unsettled (unsettled groups).
    /// The admission hooks read only the key held, which the reading's own key fixes.
    fn tested_state(
        &self,
        p: usize,
        (opening, opened): (&Opening, &ChordSegment),
    ) -> impl PartialEq + std::fmt::Debug {
        let exit = &self.exits.keys[p];
        let next = &opening.reading;
        if self.listener {
            let state = self.exits.listener_state_after(p, opening, opened, self.moment);
            let entry = self.exits.entries_read(self.moment)[p];
            return (None, None, Some((state.map(|state| state.play), entry)));
        }
        let marks = self.moment.layers.cloud.get(exit.hypothesis.0 as usize).copied().unwrap_or(0);
        let unsettled = exit.segment.map(|s| opens_unsettled(marks & UNSETTLED != 0, &s.reading(), next));
        let held = exit.memory.map(|m| m.entering(next.function.key, self.moment.index as u32).held);
        let read = held.map(|mut held| {
            held.own_chord_heard |= held.before.is_some_and(|before| !is_diatonic(next.chord, before));
            held.before.filter(|_| !is_borne_out(&held))
        });
        (read, unsettled, None)
    }

    /// Records a fingerprint of what each exit hears, sorted: its last segment and the state it leaves for each
    /// reading proposed. Describes the first few exits that hear what an earlier one hears.
    pub fn record_hearings(&self, audit: &mut SliceAudit, proposals: &Proposals) {
        let readers = Readers::of(self.rules);
        let mut prints: Vec<(u64, usize)> = (0..self.exits.keys.len())
            .filter(|&p| self.exits.keys[p].segment.is_some())
            .map(|p| {
                let mut states: Vec<(String, u64)> = proposals
                    .openings
                    .iter()
                    .map(|o| {
                        let chord = proposals.chords[o.chord_index].chord;
                        let state = self.exits.state_after(p, o, chord, (self.moment, &readers));
                        (format!("{:?} {:?}", o.reading, o.bass), state)
                    })
                    .collect();
                states.sort();
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                self.segment_of(p).hash(&mut hasher);
                states.hash(&mut hasher);
                (hasher.finish(), p)
            })
            .collect();
        prints.sort_unstable();
        let twice = prints.windows(2).filter(|pair| pair[0].0 == pair[1].0);
        let described = twice.take(DESCRIBED).map(|pair| {
            format!("slice {}: {} and {}", audit.slice, self.history(pair[0].1), self.history(pair[1].1))
        });
        audit.described_twice = described.collect();
        audit.hearings = prints.into_iter().map(|(print, _)| print).collect();
    }

    /// Describes an exit's last segments, oldest first, and what it remembers of the key held.
    fn history(&self, p: usize) -> String {
        let layers = self.moment.layers;
        let mut last = self.exits.keys[p].hypothesis;
        let mut segments = Vec::new();
        while last != KeyHypothesisId::NONE && segments.len() < 4 {
            let segment = layers.segment(last);
            segments.push(format!(
                "{}:{} {}",
                segment.heard.start,
                segment.function.key.name(),
                segment.label().figure()
            ));
            last = layers.key.get(last).previous;
        }
        segments.reverse();
        let memory = self.exits.keys[p].memory.map(|m| format!("{:?} {:?}", m.held, m.open));
        format!("[{}] {}", segments.join(", "), memory.unwrap_or_default())
    }

    /// Describes an exit's last segment, leaving out what follows from rule weights.
    fn segment_of(&self, p: usize) -> String {
        let Some(mut segment) = self.exits.keys[p].segment else { return "start".into() };
        segment.heard.bass.rival_cost = 0.0;
        format!("{:?} {:?}", segment.heard, segment.function)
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

/// Records what became of the hypotheses proposed at a slice: those the tests ruled out, those held beside the
/// beam, which this search never keeps, and, from the counts held before and after each, those left out as
/// dormant members of unsettled groups and those the safety stop left out.
pub fn record_held(
    audit: &mut SliceAudit,
    pending: &Pending,
    ruled: RuledOut,
    [(tested, grouped), (before_stop, kept)]: [(usize, usize); 2],
) {
    audit.add(Outcome::Contradicted, ruled.contradicted, String::new);
    audit.add(Outcome::NoChordEntry, ruled.no_chord_entry, String::new);
    let beside = pending.detail.hypotheses.len();
    audit.add(Outcome::BesideBeam, beside, || format!("{beside} hypotheses held beside the beam"));
    let listener = audit.listener.as_ref().map(|r| (r.ruled, r.merged(), r.proposed));
    if let Some((opening, merged, _)) = listener {
        audit.add(Outcome::OutsideOpeningScale, opening.by_scale, String::new);
        audit.add(Outcome::OpeningSharpened, opening.by_sign, String::new);
        audit.add(Outcome::MergedState, merged, String::new);
        audit.add(Outcome::KeyOutOfPlay, opening.by_key, String::new);
    }
    let through = ruled.contradicted + ruled.no_chord_entry + listener.map_or(tested, |l| l.2);
    let proposed = pending.key.hypotheses.len();
    audit.add(Outcome::Unaccounted, proposed.abs_diff(through), || {
        format!("{proposed} proposed, {through} accounted for by the tests of evidence")
    });
    if let Some((opening, merged, from_evidence)) = listener {
        let accounted =
            (opening.by_scale + opening.by_sign + opening.by_key + merged + tested) - opening.named_anew;
        audit.add(Outcome::Unaccounted, from_evidence.abs_diff(accounted), || {
            format!("{from_evidence} came to the listener state, {accounted} accounted for")
        });
    }
    let dormant = tested - grouped;
    audit.add(Outcome::Dormant, dormant, || format!("{dormant} members of unsettled groups left out"));
    let stopped = before_stop - kept;
    audit.add(Outcome::SafetyStopped, stopped, || format!("{stopped} of {before_stop} left out"));
    audit.add(Outcome::Kept, kept, String::new);
}
