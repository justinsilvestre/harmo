//! One slice of the search: the hypotheses it proposes before pruning, timed layer by layer.

use crate::engine::bass::Bass;
use crate::engine::hypothesis::Hypothesis;
use crate::engine::merged::merge_key;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::parents::Level;
use crate::engine::parents::hearing::hearings;
use crate::engine::parents::seventh::seventh_hearings;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::audit::{SliceAudit, View};
use crate::engine::search::candidate_cut::CandidateCut;
use crate::engine::search::continuations::{continuations, extend_chord_hypotheses};
use crate::engine::search::exits::{ChordExits, Exits, Predecessor};
use crate::engine::search::near_copies::Recent;
use crate::engine::search::pending::Pending;
use crate::engine::search::proposals::{Opening, Proposals, ProposedChord, propose, propose_chords};
use crate::engine::search::segment_extension::held_bass_after;
use crate::engine::search::timing::{SearchPart, Stopwatch};
use std::collections::HashMap;
use std::ops::Range;

/// The search's rules and settings, and the time it has spent on each part so far.
pub struct Search<'a> {
    pub rules: &'a RuleSet,
    pub config: &'a Config,
    pub stopwatch: Stopwatch,
    /// The first slice of each slice's stretch of sounding notes (see `near_copies::stretch_starts`).
    pub stretches: &'a [u32],
    /// What became of everything proposed at the slice being searched, when it is recorded
    /// (`Config::record_holding`).
    pub audit: Option<SliceAudit>,
}

impl Search<'_> {
    /// Proposes the hypotheses of one slice: every hypothesis in the beam, or held beside it
    /// at another level of detail, extended by the slice,
    /// and every new reading of the slice opened after the hypotheses that lead into it best.
    /// The hypotheses `carried` carry other answers to the open questions of a state held in the beam, and are
    /// extended and opened after as those in the beam are (`search::listener::answers`).
    /// Also returns the readings that the limit on candidates dropped, when they are recorded.
    pub fn step(
        &mut self,
        moment: &Moment,
        (beam, detail, carried): (&[KeyHypothesisId], &[KeyHypothesisId], &[KeyHypothesisId]),
    ) -> (Pending, Option<CandidateCut>) {
        let chords = propose_chords(moment, self.rules);
        self.stopwatch.lap(SearchPart::Chord);
        let held: Vec<KeyHypothesisId> = beam.iter().chain(carried).chain(detail).copied().collect();
        let mut exits = self.exits(moment, &held, &chords);
        let mut proposals = propose(chords, moment, self.rules, self.config, &exits.held_keys());
        self.stopwatch.lap(SearchPart::Key);
        exits.detail_start = exits.keys.len() - detail.len();
        if crate::engine::search::state_census::is_on() {
            crate::engine::search::state_census::take(moment, &exits, &proposals, self.rules);
            crate::engine::search::state_census::take_held(moment, &held, self.rules);
        }
        if self.config.merged_margin > 0.0 && !self.config.hold_by_evidence {
            let recent = Recent {
                layers: moment.layers,
                slices: moment.slices,
                stretches: self.stretches,
                at: moment.index,
                window: self.config.history_window,
            };
            exits.histories = exits.keys.iter().map(|exit| recent.print_of(exit.hypothesis)).collect();
            if let Some(kin) = self.config.merged_kin {
                exits.spans = exits.keys.iter().map(|exit| recent.spans_of(exit.hypothesis, kin)).collect();
            }
        }
        if self.config.hearing_parent_margin > 0.0 && !self.config.hold_by_evidence {
            exits.hearings = hearings(&exits, moment, self.config.history_window);
        }
        if self.config.seventh_parent_margin > 0.0 && !self.config.hold_by_evidence {
            exits.seventh_hearings = seventh_hearings(&exits, moment, self.config.history_window);
        }
        let at = |level: Level| move |&hypothesis: &KeyHypothesisId| (hypothesis, level);
        let levels: Vec<(KeyHypothesisId, Level)> = (beam.iter().map(at(Level::Beam)))
            .chain(detail.iter().map(at(Level::Detail)))
            .chain(carried.iter().map(at(Level::Beam)))
            .collect();
        if self.config.record_holding && self.config.hold_by_evidence {
            let mut audit = SliceAudit::new(moment.index);
            self.view(&exits, moment).record_hearings(&mut audit, &proposals);
            self.audit = Some(audit);
        }
        let mut pending = self.extend(moment, &levels);
        self.open(&mut pending, moment, &proposals, &exits);
        (pending, proposals.cut.take())
    }

    fn exits(&mut self, moment: &Moment, beam: &[KeyHypothesisId], chords: &[ProposedChord]) -> Exits {
        let chord_exits = ChordExits::of(moment, beam, chords, self.rules);
        self.stopwatch.lap(SearchPart::Chord);
        let mut exits = chord_exits.with_keys(moment, beam, self.rules);
        if self.config.listener_state {
            exits.read_keys_in_play();
        }
        self.stopwatch.lap(SearchPart::Key);
        exits
    }

    /// Extends the held hypotheses, each held at the level given with it.
    fn extend(&mut self, moment: &Moment, held: &[(KeyHypothesisId, Level)]) -> Pending {
        let chords = extend_chord_hypotheses(moment, held, self.rules, &self.config.detail);
        self.stopwatch.lap(SearchPart::Chord);
        let pending = continuations(moment, held, chords, self.rules);
        self.stopwatch.lap(SearchPart::Key);
        pending
    }

    fn view<'a>(&'a self, exits: &'a Exits, moment: &'a Moment<'a>) -> View<'a> {
        View {
            exits,
            moment,
            rules: self.rules,
            needs_sign: self.config.key_entry_sign,
            listener: self.config.listener_state,
        }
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
        trace::Tried { outcome, keys, previous: exit.segment.map(|s| s.label()), previous_start, signs }
    }

    /// Adds a hypothesis for each new reading after each hypothesis that it opens after.
    fn open(&mut self, pending: &mut Pending, moment: &Moment, proposals: &Proposals, exits: &Exits) {
        let mut audit = self.audit.take();
        let predecessors = |opening: &Opening| match self.config.hold_by_evidence {
            true => {
                let opened = &proposals.chords[opening.chord_index].segment;
                exits.parents_by_state(opening, opened, moment, (self.rules, self.config)).into_iter()
            }
            false => exits.predecessors_merging(opening, moment, self.rules, self.config).into_iter(),
        };
        let mut leads: Vec<(&Opening, Predecessor)> = Vec::new();
        for opening in &proposals.openings {
            let parents: Vec<_> = predecessors(opening).collect();
            if crate::engine::search::listener::trace::is_on()
                && !crate::engine::search::listener::watch::is_on()
            {
                self.watch_opening(moment, opening, exits, parents.len());
            }
            if crate::engine::search::listener::watch::is_on() {
                self.watch_opening(moment, opening, exits, parents.len());
                let merges: Vec<(KeyHypothesisId, Vec<KeyHypothesisId>)> = (parents.iter())
                    .map(|(p, merged)| {
                        (exits.keys[p.exit].hypothesis, merged.iter().map(|m| m.hypothesis).collect())
                    })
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
                    let beside = predecessor.level == Level::Detail;
                    let key = merge_key(parent, beside, &opening.reading.function, chord);
                    pending.merged.insert(key, merged);
                }
                leads.push((opening, predecessor));
            }
        }
        self.audit = audit;
        self.stopwatch.lap(SearchPart::Key);
        let follows_answer = self.config.listener_state;
        let mut opened =
            Opened { proposals, exits, moment, follows_answer, chord_hypotheses: HashMap::new() };
        let reads: Vec<Range<u32>> = leads
            .iter()
            .map(|(opening, predecessor)| opened.chord_hypothesis(pending, opening, predecessor))
            .collect();
        self.stopwatch.lap(SearchPart::Chord);
        for ((opening, predecessor), all_reads) in leads.into_iter().zip(reads) {
            let parent = exits.keys[predecessor.exit].hypothesis;
            let (unit, score) = (opening.reading.function, predecessor.score.key + opening.fit.key);
            let admitted = opening.admitted;
            for (reads, level) in pending.chord.levels_of(all_reads, predecessor.level, &self.config.detail) {
                pending.at(level).add(Hypothesis { parent, previous: parent, reads, unit, score, admitted });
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
    /// Whether a new segment's bass is one answer among the members that may be the bass
    /// (`search::listener::bass`).
    follows_answer: bool,
    /// The new chord hypothesis for each chord hypothesis left, each proposed chord, by its index,
    /// and each level of detail.
    chord_hypotheses: HashMap<(ChordHypothesisId, usize, Level), Range<u32>>,
}

impl Opened<'_> {
    /// Returns the chord hypothesis in which the opening's chord opens after the predecessor's chord hypothesis.
    fn chord_hypothesis(
        &mut self,
        pending: &mut Pending,
        opening: &Opening,
        predecessor: &Predecessor,
    ) -> Range<u32> {
        let chord_exit = &self.exits.chords[self.exits.keys[predecessor.exit].chord_exit];
        let mut unit = self.proposals.chords[opening.chord_index].segment;
        if self.follows_answer {
            unit = crate::engine::search::listener::bass::opened(unit);
        }
        let parent = chord_exit.chord_hypothesis;
        if parent != ChordHypothesisId::NONE {
            unit.held_bass =
                held_bass_after(&self.moment.layers.chord.get(parent).unit, unit.chord, self.moment);
        }
        let reads = self.moment.index as u32;
        self.chord_hypotheses
            .entry((chord_exit.chord_hypothesis, opening.chord_index, predecessor.level))
            .or_insert_with(|| {
                let score = predecessor.score.chord + opening.fit.chord;
                let parent = chord_exit.chord_hypothesis;
                let hypothesis = Hypothesis { parent, previous: parent, reads, unit, score, admitted: None };
                pending.chord.add_with_rivals(hypothesis, &Bass::default())
            })
            .clone()
    }
}
