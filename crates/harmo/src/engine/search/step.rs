//! One slice of the search: the hypotheses it proposes before the tests of evidence, timed layer by layer.

use crate::engine::bass::Bass;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::merged::merge_key;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::audit::{SliceAudit, View};
use crate::engine::search::continuations::{continuations, extend_chord_hypotheses};
use crate::engine::search::exits::{Exits, Predecessor};
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::{Opening, Proposals, propose, propose_chords};
use crate::engine::search::segment_extension::held_bass_after;
use crate::engine::search::timing::{SearchPart, Stopwatch};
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
    /// Whether the test of a change in play at an opening is lifted at the slice being searched
    /// (`change::unsettled_at_opening`).
    pub change_lifted: bool,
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
        exits.change_lifted = self.change_lifted;
        let proposals = propose(chords, moment, self.rules, &exits.held_keys());
        self.stopwatch.lap(SearchPart::Key);
        if self.config.record_holding {
            self.audit = Some(SliceAudit::new(moment.index));
        }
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

    fn view<'a>(&'a self, exits: &'a Exits, moment: &'a Moment<'a>) -> View<'a> {
        View { exits, moment, rules: self.rules }
    }

    /// Tells the probe's watch and the trace of a new reading proposed: after how many held hypotheses it opens,
    /// and what kept it from opening after the others.
    fn watch_opening(&self, moment: &Moment, opening: &Opening, exits: &Exits, parents: usize) {
        let r = opening.reading;
        let label =
            crate::theory::label::Label::new(r.function.key, r.function.tonicized, r.chord, opening.bass);
        let view = self.view(exits, moment);
        let outcomes: Vec<_> = (0..exits.keys.len()).map(|p| view.tested(p, opening)).collect();
        let mut tested = std::collections::BTreeMap::new();
        for outcome in &outcomes {
            let name = outcome.map_or("open".to_string(), |o| format!("{o:?}"));
            *tested.entry(name).or_insert(0) += 1;
        }
        crate::engine::search::listener::watch::opening(moment, &label, parents, &tested);
        if crate::engine::search::listener::trace::follows_opening(moment, &label) {
            let tried = outcomes
                .iter()
                .enumerate()
                .map(|(p, &outcome)| self.tried(moment, exits, (p, opening), outcome));
            crate::engine::search::listener::trace::opening(moment, label, parents, tried.collect());
        }
    }

    /// Returns, for the trace, what became of a new reading after the hypothesis of one exit: the test that kept it
    /// out, the keys the hypothesis holds and since where, and, where no sign was heard, the tests of a sign made.
    fn tried(
        &self,
        moment: &Moment,
        exits: &Exits,
        (p, opening): (usize, &Opening),
        outcome: Option<crate::engine::search::audit::Outcome>,
    ) -> crate::engine::search::listener::trace::Tried {
        use crate::engine::search::audit::Outcome;
        use crate::engine::search::listener::trace;
        let exit = &exits.keys[p];
        let keys = exit.memory.map(|memory| trace::keys_held(moment, exit.hypothesis, memory.play));
        let signs = match outcome {
            Some(Outcome::NoSign | Outcome::NotAdmitted) => exits.sign_tests(p, opening, moment),
            _ => Vec::new(),
        };
        let previous_start = exit.segment.map(|s| s.heard.start as usize);
        let rehears = exits.rehears(p);
        let owed = (outcome == Some(Outcome::Unresolved))
            .then(|| exits.owed(p, moment, opening.reading.chord))
            .flatten();
        trace::Tried {
            outcome,
            keys,
            previous: exit.segment.map(|s| s.label()),
            previous_start,
            signs,
            rehears,
            owed,
        }
    }

    /// Adds a hypothesis for each new reading after each hypothesis that it opens after.
    fn open(&mut self, pending: &mut Pending, moment: &Moment, proposals: &Proposals, exits: &Exits) {
        let mut audit = self.audit.take();
        let predecessors = |opening: &Opening| {
            let opened = &proposals.chords[opening.chord_index].segment;
            exits.parents_by_state(opening, opened, moment, (self.rules, self.config))
        };
        let mut leads: Vec<(&Opening, Predecessor)> = Vec::new();
        for opening in &proposals.openings {
            let parents = predecessors(opening);
            if crate::engine::search::listener::trace::is_on()
                && !crate::engine::search::listener::watch::is_on()
            {
                self.watch_opening(moment, opening, exits, parents.len());
            }
            if crate::engine::search::listener::watch::is_on() {
                self.watch_opening(moment, opening, exits, parents.len());
                let merges: Vec<(KeyHypothesisId, Vec<KeyHypothesisId>)> = (parents.iter())
                    .map(|(p, merged)| (exits.keys[p.exit].hypothesis, merged.clone()))
                    .collect();
                crate::engine::search::listener::watch::opening_merges(moment, &merges);
            }
            if let Some(audit) = audit.as_mut() {
                let opened = &proposals.chords[opening.chord_index].segment;
                self.view(exits, moment).record_opening(audit, (opening, opened), &parents);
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
            for reads in pending.chord.ids_of(all_reads) {
                pending.key.add(Hypothesis { parent, previous: parent, reads, unit });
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
