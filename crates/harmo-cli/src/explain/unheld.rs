//! Why no interpretation holds a reading when the readings of a moment are offered: whether an interpretation
//! held it earlier and how it lost it, or which rule kept it from opening.

use crate::explain::moment::{Moment, UnofferedOutput, best_holder};
use harmo::engine::finding::Explainer;
use harmo::engine::history::segment_at;
use harmo::engine::key::hooks::{HeldKey, KeyAdmitContext};
use harmo::engine::model::{KeyHypothesisId, Reading};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::output::analysis::{ReadingOutput, reading_output};
use harmo::rules::function::vocabulary::interpret;
use harmo::theory::chord::{Chord, QUALITIES};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use serde::Serialize;

/// Where an interpretation last held the reading, in quarter notes.
#[derive(Serialize)]
pub struct PlaceOutput {
    pub time: f64,
    pub measure: String,
}

/// What a moment's search says of a reading that no interpretation holds when the readings are offered.
#[derive(Serialize, Default)]
pub struct NeverHeldOutput {
    /// The last slice after which an interpretation held it, when one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_held: Option<PlaceOutput>,
    /// Whether every interpretation holding it then was held beside the beam, at another level of detail,
    /// where the search records nothing of what it drops.
    pub beside_beam: bool,
    /// How the interpretations holding it heard the moment after that slice, when they went on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then_heard_as: Option<ReadingOutput>,
    /// The keys in which interpretations held when the readings are offered hear the same chord at the moment.
    pub chord_keys: Vec<String>,
    /// The rule that does not let the interpretation ranked first before the moment open the reading there,
    /// when one does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruled_out: Option<RuledOutOutput>,
}

/// What a rule found against opening a reading of the moment that the name accepts, after the interpretation
/// ranked first just before it.
#[derive(Serialize)]
pub struct RuledOutOutput {
    pub rule: &'static str,
    /// The kind of the rule's finding against the reading, as its principles name it.
    pub kind: &'static str,
    /// The key of the reading ruled out.
    pub key: String,
    /// The key that the interpretation ranked first holds.
    pub held: String,
    /// Whether the rules let no interpretation held just before the moment open the reading.
    pub by_all: bool,
}

impl Moment<'_> {
    /// Explains a reading that no interpretation holds when the readings are offered. `named` accepts the
    /// labels the reading may be.
    pub fn never_held(&self, named: &dyn Fn(&Label) -> bool) -> UnofferedOutput {
        let analysis = &self.search.analysis;
        let slices = &self.search.slices;
        let until = lagged_slice(slices, self.at, self.search.config.offers.offer_lag);
        let mut never = NeverHeldOutput::default();
        let mut output = UnofferedOutput::status("never_held");
        let holds = |hypothesis: KeyHypothesisId| {
            segment_at(analysis, hypothesis, self.at).is_some_and(|segment| named(&segment.label()))
        };
        if let Some((last, holders)) =
            (self.at..until).rev().find_map(|s| self.holders(s, &holds).map(|h| (s, h)))
        {
            let heard = Heard::through(analysis, slices, self.at, last);
            let pool = OfferPool::heard(&heard).expect("a beam holds the reading");
            let (holder, rank) =
                best_holder(&heard, &pool.hypotheses, &holds).expect("a hypothesis holds it");
            output = UnofferedOutput {
                status: "never_held",
                ..self.compared(&heard, (pool.hypotheses[0], holder), rank)
            };
            never.last_held = Some(self.place(last));
            let beam = heard.latest_beam().expect("a beam holds the reading");
            never.beside_beam = holders.iter().all(|holder| !beam.iter().any(|kept| kept == *holder));
            never.then_heard_as = self.continued(last + 1, &holders);
        } else {
            never.ruled_out = self.ruled_out(named);
        }
        never.chord_keys = self.chord_keys(until, named);
        output.never_held = Some(never);
        output
    }

    /// What the rules found against opening a reading of the moment's slice that `named` accepts after the
    /// hypothesis ranked first before the slice, if they do not let it open there.
    fn ruled_out(&self, named: &dyn Fn(&Label) -> bool) -> Option<RuledOutOutput> {
        let rules = &self.search.rules;
        let held = self.held_before()?;
        let near = |key: &HeldKey| {
            let tonics = key.key.tonic - 7..=key.key.tonic + 7;
            tonics.flat_map(|tonic| [Mode::Major, Mode::Minor].map(|mode| Key::new(tonic, mode)))
        };
        let keys: Vec<Key> = held.iter().flat_map(near).collect();
        let readings: Vec<Reading> = named_labels(&keys, named).iter().filter_map(reading_of).collect();
        let admitted_after = |key: HeldKey| move |reading: &Reading| rules.key.admits(Some(key), reading);
        if readings.is_empty() || readings.iter().any(admitted_after(held[0])) {
            return None;
        }
        let by_all = !held.iter().any(|&key| readings.iter().any(admitted_after(key)));
        let (rule, kind) = self.finding_against(held[0], &readings[0])?;
        let (key, held) = (readings[0].function.key.name(), held[0].key.name());
        Some(RuledOutOutput { rule, kind, key, held, by_all })
    }

    /// The keys that the hypotheses held after the slice before the moment's hold, as admission hooks read them,
    /// the beam's first, ranked first, leading.
    fn held_before(&self) -> Option<Vec<HeldKey>> {
        let (analysis, slices) = (&self.search.analysis, &self.search.slices);
        let before = self.at.checked_sub(1)?;
        let heard = Heard::through(analysis, slices, before, before);
        let detail = heard.detail(before);
        let held = heard.latest_beam()?.iter().chain(detail.iter().flat_map(|d| d.iter()));
        let key_of = |hypothesis: KeyHypothesisId| {
            let segment = analysis.layers.segment(hypothesis);
            let held = analysis.layers.key_memory.get(hypothesis).after(&segment, slices).held;
            HeldKey { key: held.key, diatonic_heard: held.diatonic_heard }
        };
        Some(held.map(key_of).collect())
    }

    /// The first rule, with the kind of its finding, that records a finding against opening the reading after
    /// an interpretation holding `held`.
    fn finding_against(&self, held: HeldKey, reading: &Reading) -> Option<(&'static str, &'static str)> {
        let rules = &self.search.rules;
        let context = KeyAdmitContext { held: Some(held), next: reading };
        let on = rules.rules.iter().zip(&rules.params).zip(&rules.weights).filter(|(_, w)| **w != 0.0);
        let mut found = Vec::new();
        for ((rule, params), _) in on {
            for explainer in rule.explainers {
                if let Explainer::KeyAdmit(assess) = explainer {
                    assess(&context, params, &mut found);
                }
            }
            if let Some(finding) = found.first() {
                return Some((rule.id, finding.kind));
            }
        }
        None
    }

    /// The hypotheses held after slice `slice` (in the beam or beside it) that `holds` accepts, if any.
    fn holders(&self, slice: usize, holds: &dyn Fn(KeyHypothesisId) -> bool) -> Option<Vec<KeyHypothesisId>> {
        let heard = Heard::through(&self.search.analysis, &self.search.slices, self.at, slice);
        let pool = OfferPool::heard(&heard)?;
        let holders: Vec<KeyHypothesisId> = pool.hypotheses.iter().copied().filter(|&h| holds(h)).collect();
        (!holders.is_empty()).then_some(holders)
    }

    /// How the best hypothesis held after `slice` that continues one of `holders` reads the moment.
    fn continued(&self, slice: usize, holders: &[KeyHypothesisId]) -> Option<ReadingOutput> {
        let analysis = &self.search.analysis;
        let heard = Heard::through(analysis, &self.search.slices, self.at, slice);
        let pool = OfferPool::heard(&heard)?;
        let child = pool
            .hypotheses
            .iter()
            .copied()
            .find(|&h| holders.contains(&analysis.layers.key.get(h).parent))?;
        let segment = segment_at(analysis, child, self.at)?;
        Some(reading_output(&segment.label(), segment.function.category))
    }

    /// The keys in which the interpretations held after `slice` hear the moment's chord as a reading that
    /// `named` accepts would, with the same root and quality.
    fn chord_keys(&self, slice: usize, named: &dyn Fn(&Label) -> bool) -> Vec<String> {
        let heard = Heard::through(&self.search.analysis, &self.search.slices, self.at, slice);
        let Some(pool) = OfferPool::heard(&heard) else { return vec![] };
        let readings: Vec<Label> =
            pool.hypotheses.iter().filter_map(|&h| heard.reading_at(h, self.at)).collect();
        let tonics = readings.iter().map(|label| label.key.tonic);
        let (low, high) = (tonics.clone().min().unwrap_or(0) - 7, tonics.max().unwrap_or(0) + 7);
        let keys: Vec<Key> = (low..=high)
            .flat_map(|tonic| [Mode::Major, Mode::Minor].map(|mode| Key::new(tonic, mode)))
            .collect();
        let wanted = named_labels(&keys, named);
        let same_chord =
            |label: &Label| wanted.iter().any(|w| w.root == label.root && w.quality == label.quality);
        let mut names: Vec<String> = vec![];
        for label in readings.iter().filter(|label| same_chord(label)) {
            let name = label.key.name();
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    pub(crate) fn place(&self, slice: usize) -> PlaceOutput {
        let time = self.search.slices[slice].start;
        PlaceOutput { time, measure: self.measure_name(time) }
    }
}

/// The reading that a label names, with the function the vocabulary gives it, if the vocabulary reads it.
fn reading_of(label: &Label) -> Option<Reading> {
    let chord = Chord::new(label.root, label.quality);
    let function = interpret(label.key, chord).into_iter().find(|f| f.tonicized == label.tonicized)?;
    Some(Reading { chord, function })
}

/// The labels in or applied within `keys` that `named` accepts: every chord on a root within an octave's
/// worth of fifths of the key's tonic, of every quality, over each of its members, plain or applied to a key
/// near the tonic.
pub fn named_labels(keys: &[Key], named: &dyn Fn(&Label) -> bool) -> Vec<Label> {
    let mut found: Vec<Label> = vec![];
    let mut seen: Vec<Key> = vec![];
    for &key in keys {
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let tonicized = (key.tonic - 7..=key.tonic + 7)
            .flat_map(|tonic| [Mode::Major, Mode::Minor].map(|mode| Some(Key::new(tonic, mode))));
        for applied in std::iter::once(None).chain(tonicized) {
            for root in key.tonic - 12..=key.tonic + 12 {
                for quality in QUALITIES {
                    let chord = Chord::new(root, quality);
                    for bass in chord.members() {
                        let label = Label::new(key, applied, chord, bass);
                        if named(&label) && !found.contains(&label) {
                            found.push(label);
                        }
                    }
                }
            }
        }
    }
    found
}
