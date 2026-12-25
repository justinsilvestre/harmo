//! One slice of the search: the hypotheses it proposes before the tests of evidence, timed layer by layer.

use crate::engine::bass::Bass;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::listened::unrecorded;
use crate::engine::merged::merge_key;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::{KeptOut, Opens, OpensAfter};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::audit::{Outcome, SliceAudit, View};
use crate::engine::search::continuations::{continuations, extend_chord_hypotheses};
use crate::engine::search::decisions::SliceDecisions;
use crate::engine::search::exits::{Exits, Predecessor};
use crate::engine::search::listener::{trace, watch};
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::{Opening, Proposals, propose, propose_chords};
use crate::engine::search::segment_extension::held_bass_after;
use crate::engine::search::timing::{SearchPart, Stopwatch};
use crate::theory::label::Label;
use std::collections::HashMap;
use std::ops::Range;

/// The search's rules and settings, and the time it has spent on each part so far.
pub struct Search<'a> {
    pub rules: &'a RuleSet,
    pub config: &'a Config,
    pub stopwatch: Stopwatch,
    /// What became of everything proposed at the slice being searched, when it is recorded
    /// (`Config::record_holding`).
    pub audit: Option<SliceAudit>,
    /// What each step decided at the slice being searched, when it is recorded (`Config::record_decisions`).
    pub decisions: Option<SliceDecisions>,
}

impl Search<'_> {
    /// Proposes the hypotheses of one slice: every hypothesis held extended by the slice, and every new reading of
    /// the slice opened after the hypotheses it may open after.
    /// The hypotheses `carried` carry other answers to the open questions of a state held, and are extended and
    /// opened after as those held are (`search::listener::answers`).
    pub fn step(
        &mut self,
        moment: &Moment,
        (held, carried): (&[KeyHypothesisId], &[KeyHypothesisId]),
    ) -> Pending {
        let chords = propose_chords(moment, self.rules);
        self.stopwatch.lap(SearchPart::Chord);
        let held: Vec<KeyHypothesisId> = held.iter().chain(carried).copied().collect();
        let mut exits = self.exits(moment, &held);
        let proposals = propose(chords, moment, self.rules, &exits.held_keys());
        self.stopwatch.lap(SearchPart::Key);
        if self.config.record_holding {
            self.audit = Some(SliceAudit::new(moment.index));
        }
        self.decisions = self.config.record_decisions.then(|| SliceDecisions::of(&proposals));
        let mut pending = self.extend(moment, &held);
        exits.set_rehearing(&crate::engine::search::listener::rehear::ruled_out(&pending, moment));
        self.open(&mut pending, moment, &proposals, &exits);
        pending
    }

    fn exits(&mut self, moment: &Moment, held: &[KeyHypothesisId]) -> Exits {
        let mut exits = Exits::of(moment, held);
        exits.read_keys_in_play();
        self.stopwatch.lap(SearchPart::Key);
        exits
    }

    /// Extends the held hypotheses.
    fn extend(&mut self, moment: &Moment, held: &[KeyHypothesisId]) -> Pending {
        let chords = extend_chord_hypotheses(moment, held, self.rules);
        self.stopwatch.lap(SearchPart::Chord);
        let pending = continuations(moment, held, chords);
        self.stopwatch.lap(SearchPart::Key);
        pending
    }

    /// Tells the probe's watch and the trace of a new reading proposed: after how many held hypotheses it opens,
    /// and what was decided of it after each.
    fn tell_opening(
        &self,
        (moment, exits): (&Moment, &Exits),
        opening: &Opening,
        (decided, parents): (&OpensAfter, usize),
    ) {
        let r = opening.reading;
        let label = Label::new(r.function.key, r.function.tonicized, r.chord, opening.bass);
        if watch::is_on() {
            let mut tested = std::collections::BTreeMap::new();
            for (_, why) in &decided.left_out {
                *tested.entry(format!("{:?}", Outcome::from(*why))).or_insert(0) += 1;
            }
            if !decided.kept.is_empty() {
                tested.insert("open".to_string(), decided.kept.len());
            }
            watch::opening(moment, &label, parents, &tested);
        }
        if trace::follows_opening(moment, &label) {
            let mut after: Vec<(usize, Result<Opens, KeptOut>)> =
                decided.kept.iter().map(|&(position, why)| (position, Ok(why))).collect();
            after.extend(decided.left_out.iter().map(|&(position, why)| (position, Err(why))));
            after.sort_unstable_by_key(|(position, _)| *position);
            let tried = after.into_iter().map(|after| self.tried((moment, exits), opening, after));
            trace::opening(moment, label, parents, tried.collect());
        }
    }

    /// Returns, for the trace, what was decided of a new reading after the hypothesis of one exit, with every other
    /// test that would have kept it out, the keys the hypothesis holds and since where, and, where its key was not let
    /// in, the tests of a sign made.
    fn tried(
        &self,
        (moment, exits): (&Moment, &Exits),
        opening: &Opening,
        (position, decision): (usize, Result<Opens, KeptOut>),
    ) -> trace::Tried {
        let exit = &exits.keys[position];
        let stops = unrecorded(|| exits.stops(position, opening, moment, self.rules));
        debug_assert_eq!(stops.first().copied(), decision.err());
        let signs = match decision {
            Err(KeptOut::NoSign | KeptOut::NotAdmitted) => {
                unrecorded(|| exits.sign_tests(position, opening, moment))
            }
            _ => Vec::new(),
        };
        let owed = match decision {
            Err(KeptOut::PedalLeft(note) | KeptOut::Unresolved(note)) => {
                Some(trace::Culprit::of(note, (moment.slices, moment.index)))
            }
            _ => None,
        };
        trace::Tried {
            decision,
            also: stops.into_iter().skip(1).collect(),
            keys: exit.memory.map(|memory| trace::keys_held(moment, exit.hypothesis, memory.play)),
            previous: exit.segment.map(|s| s.label()),
            previous_start: exit.segment.map(|s| s.heard.start as usize),
            signs,
            owed,
        }
    }

    /// Adds a hypothesis for each new reading after each hypothesis that it opens after.
    fn open(&mut self, pending: &mut Pending, moment: &Moment, proposals: &Proposals, exits: &Exits) {
        let mut audit = self.audit.take();
        let mut leads: Vec<(&Opening, Predecessor)> = Vec::new();
        for opening in &proposals.openings {
            let read = (opening, &proposals.chords[opening.chord_index].segment);
            let decided = exits.opens_after(opening, moment, self.rules);
            let parents = exits.parents_by_state(&decided.kept, read, moment, self.config);
            if trace::is_on() || watch::is_on() {
                self.tell_opening((moment, exits), opening, (&decided, parents.len()));
            }
            if watch::is_on() {
                let merges: Vec<(KeyHypothesisId, Vec<KeyHypothesisId>)> = (parents.iter())
                    .map(|(p, merged)| (exits.keys[p.exit].hypothesis, merged.clone()))
                    .collect();
                watch::opening_merges(moment, &merges);
            }
            if let Some(decisions) = self.decisions.as_mut() {
                decisions.record_opening(opening, &decided);
            }
            if let Some(audit) = audit.as_mut() {
                View { exits, moment }.record_opening(audit, read, (&decided, &parents));
            }
            for (predecessor, merged) in parents {
                if !merged.is_empty() {
                    let parent = exits.keys[predecessor.exit].hypothesis;
                    let chord = &proposals.chords[opening.chord_index].segment.chord;
                    let key = merge_key(parent, &opening.reading.function, chord);
                    pending.merged.insert(key, merged);
                }
                leads.push((opening, predecessor));
            }
        }
        self.audit = audit;
        self.stopwatch.lap(SearchPart::Key);
        let mut opened = Opened { proposals, exits, moment, chord_hypotheses: HashMap::new() };
        let reads: Vec<Range<u32>> = leads
            .iter()
            .map(|(opening, predecessor)| opened.chord_hypothesis(pending, opening, predecessor))
            .collect();
        self.stopwatch.lap(SearchPart::Chord);
        for ((opening, predecessor), all_reads) in leads.into_iter().zip(reads) {
            let parent = exits.keys[predecessor.exit].hypothesis;
            let unit = opening.reading.function;
            let by = proposals.chords[opening.chord_index].by;
            for reads in pending.chord.ids_of(all_reads) {
                pending.open(Hypothesis { parent, previous: parent, reads, unit }, (by, predecessor.opens));
            }
        }
        self.stopwatch.lap(SearchPart::Key);
    }
}

/// The new chord segments opened on one slice. Each new segment is heard in a new chord hypothesis,
/// shared by every new segment of the same chord after the same chord hypothesis.
struct Opened<'a> {
    proposals: &'a Proposals,
    exits: &'a Exits,
    moment: &'a Moment<'a>,
    /// The new chord hypothesis for each chord hypothesis left and each proposed chord, by its index.
    chord_hypotheses: HashMap<(ChordHypothesisId, usize), Range<u32>>,
}

impl Opened<'_> {
    /// Returns the chord hypothesis in which the opening's chord opens after the predecessor's chord hypothesis.
    fn chord_hypothesis(
        &mut self,
        pending: &mut Pending,
        opening: &Opening,
        predecessor: &Predecessor,
    ) -> Range<u32> {
        let parent = self.exits.keys[predecessor.exit].chord_hypothesis;
        let mut unit =
            crate::engine::search::listener::bass::opened(self.proposals.chords[opening.chord_index].segment);
        if parent != ChordHypothesisId::NONE {
            unit.held_bass =
                held_bass_after(&self.moment.layers.chord.get(parent).unit, unit.chord, self.moment);
        }
        let reads = self.moment.index as u32;
        self.chord_hypotheses
            .entry((parent, opening.chord_index))
            .or_insert_with(|| {
                let hypothesis = Hypothesis { parent, previous: parent, reads, unit };
                pending.chord.add_with_rivals(hypothesis, &Bass::default())
            })
            .clone()
    }
}
