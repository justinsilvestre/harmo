//! Counts of the readings offered, doubtful and acceptable, by the rule that let them through each step and by what is wrong with
//! them.

use super::Told;
use super::faults::Fault;
use std::collections::BTreeMap;

/// How much of what is offered a rule or a fault accounts for, in frames times readings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Count {
    pub doubtful: usize,
    pub acceptable: usize,
    /// Of the doubtful, those whose key and chord are not both doubtful, so that this fault alone makes them so.
    pub alone: usize,
    /// Of the acceptable, those beside which nothing else acceptable is offered.
    pub only_acceptable: usize,
    /// How many doubtful readings past judges were asked about, and how many of them every judge called wrong.
    pub judged: usize,
    pub wrong: usize,
    /// Of the doubtful, where each stands among the acceptable readings by rank, in frames whose notes state a chord
    /// (`Standing::ALL`): the order figures of the bench, so that they add up to the bench's.
    pub standing: [usize; 4],
}

impl Count {
    fn add(&mut self, told: &Told) {
        if !told.is_doubtful() {
            self.acceptable += told.frames;
            self.only_acceptable += if told.acceptable == 1 { told.frames } else { 0 };
            return;
        }
        self.doubtful += told.frames;
        if let Some(standing) = told.standing {
            self.standing[standing.index()] += told.stated;
        }
        let is_both = told.key_fault.is_some() && told.chord_fault.is_some();
        self.alone += if is_both { 0 } else { told.frames };
        if let Some(judged) = &told.judged {
            self.judged += 1;
            self.wrong += usize::from(judged.count_wrong() == judged.judgements.len());
        }
    }

    fn merge(&mut self, other: &Count) {
        self.doubtful += other.doubtful;
        self.acceptable += other.acceptable;
        self.alone += other.alone;
        self.only_acceptable += other.only_acceptable;
        self.judged += other.judged;
        self.wrong += other.wrong;
        self.standing.iter_mut().zip(other.standing).for_each(|(mine, theirs)| *mine += theirs);
    }
}

/// A place where a fault acts.
#[derive(Clone, Debug)]
pub struct Example {
    pub piece: String,
    pub told: Told,
}

impl Example {
    /// Orders examples by how much they tell: those that every judge called wrong first, then the longest.
    fn weight(&self) -> (bool, usize) {
        let is_wrong = self.told.judged.as_ref().is_some_and(|j| j.count_wrong() == j.judgements.len());
        (is_wrong, self.told.frames)
    }
}

/// What a tally counts readings under.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Under {
    /// The rule by which they passed a step, by the step's place among those that rules tell.
    Rule(usize, String),
    /// Everything wrong with their key, or with their chord, under one name.
    Fault(&'static str),
    Case(Fault),
}

/// The steps that `Under::Rule` counts, in order.
pub const STEPS: [&str; 4] = ["Suggested", "Let in", "Borne out", "Offered"];

/// The counts of a set of pieces.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// How many frames an expert labels.
    pub frames: usize,
    pub all: Count,
    pub counts: BTreeMap<Under, Count>,
    /// For each fault, the examples that tell most, one from each piece.
    pub examples: BTreeMap<&'static str, Vec<Example>>,
}

/// How many examples a tally keeps of each fault.
const KEPT: usize = 40;

impl Tally {
    /// Counts what is offered in a piece, of which an expert labels `frames`.
    pub fn of(piece: &str, frames: usize, told: &[Told]) -> Tally {
        let mut tally = Tally { frames, ..Tally::default() };
        for reading in told {
            tally.all.add(reading);
            for under in under(reading) {
                tally.counts.entry(under).or_default().add(reading);
            }
            for fault in [reading.key_fault, reading.chord_fault].into_iter().flatten() {
                let example = || Example { piece: piece.to_string(), told: reading.clone() };
                let best = tally.examples.entry(fault.name).or_insert_with(|| vec![example()]);
                let example = example();
                if example.weight() > best[0].weight() {
                    best[0] = example;
                }
            }
        }
        tally
    }

    pub fn merge(mut self, other: Tally) -> Tally {
        self.frames += other.frames;
        self.all.merge(&other.all);
        for (under, count) in &other.counts {
            self.counts.entry(under.clone()).or_default().merge(count);
        }
        for (fault, examples) in other.examples {
            let known = self.examples.entry(fault).or_default();
            known.extend(examples);
            known.sort_by(|a, b| b.weight().cmp(&a.weight()).then_with(|| a.piece.cmp(&b.piece)));
            known.truncate(KEPT);
        }
        self
    }

    /// The rules by which readings passed a step of `STEPS`, those with the most doubtful readings first.
    pub fn rules_of(&self, step: usize) -> Vec<(&str, &Count)> {
        self.most_first(|under| match under {
            Under::Rule(of, rule) => (*of == step).then_some(rule.as_str()),
            _ => None,
        })
    }

    /// What is wrong with readings, the most frequent first.
    pub fn faults(&self) -> Vec<(&'static str, &Count)> {
        self.most_first(|under| match under {
            Under::Fault(fault) => Some(*fault),
            _ => None,
        })
    }

    /// The cases of a fault that has several, the most frequent first.
    pub fn cases_of(&self, fault: &str) -> Vec<(&'static str, &Count)> {
        self.most_first(|under| match under {
            Under::Case(found) => (found.name == fault && !found.case.is_empty()).then_some(found.case),
            _ => None,
        })
    }

    fn most_first<'a, T>(&'a self, pick: impl Fn(&'a Under) -> Option<T>) -> Vec<(T, &'a Count)> {
        let mut picked: Vec<(T, &Count)> =
            self.counts.iter().filter_map(|(under, count)| Some((pick(under)?, count))).collect();
        picked.sort_by_key(|(_, count)| std::cmp::Reverse(count.doubtful));
        picked
    }
}

fn under(told: &Told) -> impl Iterator<Item = Under> {
    let rules = &told.rules;
    let rules = [rules.suggested.as_str(), rules.let_in, rules.borne_out, rules.offered];
    let rules = rules.map(str::to_string).into_iter().enumerate();
    let faults = [told.key_fault, told.chord_fault].into_iter().flatten();
    let faults = faults.flat_map(|fault| [Under::Fault(fault.name), Under::Case(fault)]);
    rules.map(|(step, rule)| Under::Rule(step, rule)).chain(faults)
}
