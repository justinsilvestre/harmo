//! Why no interpretation holds a reading when the readings of a moment are offered: whether an interpretation
//! held it earlier and how it lost it, or whether the search proposed it at all, and if so how far below the
//! best it fell, by which rules, as a search that keeps it shows.

use crate::explain::moment::{DroppedOutput, Moment, UnofferedOutput, best_holder};
use harmo::engine::history::segment_at;
use harmo::engine::model::{KeyHypothesisId, KeySegment};
use harmo::engine::search::pruning::Pruned;
use harmo::engine::search::{Analysis, KeptReading};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::output::analysis::{ReadingOutput, reading_output};
use harmo::theory::chord::{Chord, QUALITIES};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use serde::Serialize;

/// Where an interpretation last held the reading, or where the search proposed it, in quarter notes.
#[derive(Serialize)]
pub struct PlaceOutput {
    pub time: f64,
    pub measure: String,
}

/// How a reading proposed for the moment was pruned at once.
#[derive(Serialize)]
pub struct ProposalOutput {
    pub time: f64,
    pub measure: String,
    /// `beam_margin`, `beam_width` or `chord_hypothesis_width`.
    pub cause: &'static str,
    /// Its place among all the hypotheses that competed for the beam, the first being 1.
    pub rank: usize,
    /// How far it fell below the best of them.
    pub gap: f32,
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
    /// Where the search proposed it and pruned it at once, when no interpretation ever held it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<ProposalOutput>,
    /// Whether the limit on the new readings proposed at a slice left it out.
    pub cut_at_proposal: bool,
    /// The keys in which interpretations held when the readings are offered hear the same chord at the moment.
    pub chord_keys: Vec<String>,
    /// The reading as held by a search that keeps the best interpretation holding it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forced: Option<Box<UnofferedOutput>>,
}

impl Moment<'_> {
    /// Explains a reading that no interpretation holds when the readings are offered. `named` accepts the
    /// labels the reading may be; `forced` searches again keeping the best interpretation that holds one.
    pub fn never_held(
        &self,
        named: &dyn Fn(&Label) -> bool,
        forced: &dyn Fn(KeptReading) -> Option<UnofferedOutput>,
    ) -> UnofferedOutput {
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
            if let Some(pruned) = self.pruned_holder(last + 1, named) {
                output.dropped = Some(self.dropped_output(last + 1, &pruned));
                output.merge = self.merge(last + 1, holder);
            } else if let Some(reading) = self.continued(last + 1, &holders) {
                never.then_heard_as = Some(reading);
            } else if let Some(pruned) = self.pruned_child(last + 1, &holders) {
                let label = self.pruned_label(&pruned);
                never.then_heard_as =
                    label.map(|label| reading_output(&label, pruned.segment.function.category));
                output.dropped = Some(self.dropped_output(last + 1, &pruned));
                output.merge = self.merge(last + 1, holder);
            }
        } else if let Some((slice, pruned)) =
            (self.at..=until).find_map(|s| Some((s, self.pruned_holder(s, named)?)))
        {
            let label = self.pruned_label(&pruned).expect("the pruned hypothesis reads the moment");
            never.proposed = Some(ProposalOutput {
                cause: pruned.cause.name(),
                rank: pruned.rank,
                gap: self.best_score(slice) - pruned.score,
                ..self.proposal_place(slice)
            });
            never.forced = forced(KeptReading { slice: self.at, label }).map(Box::new);
        } else {
            never.cut_at_proposal = (self.at..=until).any(|s| self.is_cut(s, named));
        }
        never.chord_keys = self.chord_keys(until, named);
        output.never_held = Some(never);
        output
    }

    /// The hypotheses held after slice `slice` (in the beam or beside it) that `holds` accepts, if any.
    fn holders(&self, slice: usize, holds: &dyn Fn(KeyHypothesisId) -> bool) -> Option<Vec<KeyHypothesisId>> {
        let heard = Heard::through(&self.search.analysis, &self.search.slices, self.at, slice);
        let pool = OfferPool::heard(&heard)?;
        let holders: Vec<KeyHypothesisId> = pool.hypotheses.into_iter().filter(|&h| holds(h)).collect();
        (!holders.is_empty()).then_some(holders)
    }

    /// The best hypothesis dropped at `slice` that reads the moment as `named` accepts.
    fn pruned_holder(&self, slice: usize, named: &dyn Fn(&Label) -> bool) -> Option<Pruned> {
        let dropped = self.search.analysis.pruned.get(slice)?;
        dropped.iter().find(|pruned| self.pruned_label(pruned).is_some_and(|label| named(&label))).copied()
    }

    /// The best hypothesis dropped at `slice` that continues one of `holders`.
    fn pruned_child(&self, slice: usize, holders: &[KeyHypothesisId]) -> Option<Pruned> {
        let dropped = self.search.analysis.pruned.get(slice)?;
        dropped.iter().find(|pruned| holders.contains(&pruned.parent)).copied()
    }

    fn pruned_label(&self, pruned: &Pruned) -> Option<Label> {
        pruned_segment_at(&self.search.analysis, pruned, self.at).map(|segment| segment.label())
    }

    /// How the best hypothesis held after `slice` that continues one of `holders` reads the moment.
    fn continued(&self, slice: usize, holders: &[KeyHypothesisId]) -> Option<ReadingOutput> {
        let analysis = &self.search.analysis;
        let heard = Heard::through(analysis, &self.search.slices, self.at, slice);
        let pool = OfferPool::heard(&heard)?;
        let child =
            pool.hypotheses.into_iter().find(|&h| holders.contains(&analysis.layers.key.get(h).parent))?;
        let segment = segment_at(analysis, child, self.at)?;
        Some(reading_output(&segment.label(), segment.function.category))
    }

    /// Reports whether the limit on new readings dropped, at `slice`, a reading of the moment that `named` accepts
    /// while keeping none.
    fn is_cut(&self, slice: usize, named: &dyn Fn(&Label) -> bool) -> bool {
        let Some(cut) = self.search.analysis.candidate_cuts.get(slice) else { return false };
        let is_named = |reading: &harmo::engine::model::Reading| {
            let function = reading.function;
            let chord = reading.chord;
            chord.members().any(|bass| named(&Label::new(function.key, function.tonicized, chord, bass)))
        };
        cut.drops(is_named)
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

    fn best_score(&self, slice: usize) -> f32 {
        let layers = &self.search.analysis.layers;
        layers.key.ranking(slice).and_then(|beam| beam.first()).map_or(0.0, |best| layers.score(best))
    }

    pub(crate) fn place(&self, slice: usize) -> PlaceOutput {
        let time = self.search.slices[slice].start;
        PlaceOutput { time, measure: self.measure_name(time) }
    }

    fn proposal_place(&self, slice: usize) -> ProposalOutput {
        let PlaceOutput { time, measure } = self.place(slice);
        ProposalOutput { time, measure, cause: "", rank: 0, gap: 0.0 }
    }

    fn dropped_output(&self, slice: usize, pruned: &Pruned) -> DroppedOutput {
        let PlaceOutput { time, measure } = self.place(slice);
        DroppedOutput {
            time,
            measure,
            cause: pruned.cause.name(),
            score_gap: self.best_score(slice) - pruned.score,
        }
    }
}

/// The segment that a pruned hypothesis gives slice `at`: its last segment, or one on its path before it.
fn pruned_segment_at(analysis: &Analysis, pruned: &Pruned, at: usize) -> Option<KeySegment> {
    let segment = pruned.segment;
    if segment.heard.start as usize <= at { Some(segment) } else { segment_at(analysis, pruned.previous, at) }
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
