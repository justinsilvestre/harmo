//! The counts behind the missed chord tally (see `missed_chord::tally`): what a beam holds,
//! why a chord is missing from it, and which rules hold it behind.

use crate::differences::beam::absence::Absence;
use crate::differences::layer::rank::LayerRank;
use crate::differences::missed_chord::beam::{BeamFinding, BeamHold};
use crate::differences::missing_reading::MissingReason;
use harmo::engine::rule::Layer;
use harmo::engine::ruleset::RuleSet;
use serde::Serialize;
use std::collections::BTreeMap;

/// Frames by what one beam holds of the analyst's chord.
#[derive(Clone, Debug, Default, Serialize)]
pub struct HoldTally {
    pub chord: RankTally,
    pub root: RankTally,
    /// Frames where a chord hypothesis kept begins a segment within a sixteenth of the analyst's onset.
    pub chord_boundary: u64,
}

/// Frames where the best hypothesis holds a reading, and where only a lower one does,
/// with the sums of rank and shortfall over the latter.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RankTally {
    pub leads: u64,
    pub behind: u64,
    pub behind_rank: u64,
    pub behind_shortfall: f64,
}

/// Frames whose analyst chord is not in the offer beam, by reason (see `MissingReason`).
#[derive(Clone, Debug, Default, Serialize)]
pub struct AbsenceTally {
    pub unproducible: u64,
    pub cut_by_width: u64,
    pub cut_by_chord_hypotheses: u64,
    pub cut_at_proposal: u64,
    pub never_held: u64,
}

/// The rules' shares of the gaps between the best hypothesis and the best one holding the analyst's chord,
/// positive where a rule favours the best hypothesis.
#[derive(Clone, Debug, Default, Serialize)]
pub struct EvidenceTally {
    pub frames: u64,
    /// The sum of the gaps.
    pub gap: f64,
    /// The sum of each rule's share, by rule id, for rules of the chord layer and of the key layer.
    pub chord_rules: BTreeMap<String, f64>,
    pub key_rules: BTreeMap<String, f64>,
}

impl HoldTally {
    pub fn add(&mut self, hold: &BeamHold) {
        self.chord.add(hold.chord);
        self.root.add(hold.root);
        self.chord_boundary += hold.chord_boundary as u64;
    }

    pub fn merge(&mut self, other: &HoldTally) {
        self.chord.merge(&other.chord);
        self.root.merge(&other.root);
        self.chord_boundary += other.chord_boundary;
    }
}

impl RankTally {
    fn add(&mut self, rank: Option<LayerRank>) {
        match rank {
            Some(LayerRank { rank: 1, .. }) => self.leads += 1,
            Some(place) => {
                self.behind += 1;
                self.behind_rank += place.rank as u64;
                self.behind_shortfall += place.shortfall as f64;
            }
            None => {}
        }
    }

    fn merge(&mut self, other: &RankTally) {
        self.leads += other.leads;
        self.behind += other.behind;
        self.behind_rank += other.behind_rank;
        self.behind_shortfall += other.behind_shortfall;
    }
}

impl AbsenceTally {
    pub fn add(&mut self, reason: MissingReason) {
        match reason {
            MissingReason::Unproducible => self.unproducible += 1,
            MissingReason::OutsideBeam(Absence::Width { .. }) => self.cut_by_width += 1,
            MissingReason::OutsideBeam(Absence::ChordHypotheses { .. }) => self.cut_by_chord_hypotheses += 1,
            MissingReason::OutsideBeam(Absence::CutAtProposal) => self.cut_at_proposal += 1,
            MissingReason::OutsideBeam(Absence::NeverHeld) => self.never_held += 1,
            MissingReason::BelowCutoff(_) => {}
        }
    }

    pub fn merge(&mut self, other: &AbsenceTally) {
        self.unproducible += other.unproducible;
        self.cut_by_width += other.cut_by_width;
        self.cut_by_chord_hypotheses += other.cut_by_chord_hypotheses;
        self.cut_at_proposal += other.cut_at_proposal;
        self.never_held += other.never_held;
    }
}

impl EvidenceTally {
    /// Adds the rules' shares of the gap below the best hypothesis of a chord held at `rank`.
    pub fn add(&mut self, rank: LayerRank, finding: &BeamFinding, rules: &RuleSet) {
        self.frames += 1;
        self.gap += rank.shortfall as f64;
        for difference in &finding.evidence {
            let layer = rules.rules.iter().find(|r| r.id == difference.rule).map(|r| r.layer());
            let sums = if layer == Some(Layer::Chord) { &mut self.chord_rules } else { &mut self.key_rules };
            *sums.entry(difference.rule.to_string()).or_default() += difference.amount as f64;
        }
    }

    pub fn merge(&mut self, other: &EvidenceTally) {
        self.frames += other.frames;
        self.gap += other.gap;
        merge_sums(&mut self.chord_rules, &other.chord_rules);
        merge_sums(&mut self.key_rules, &other.key_rules);
    }
}

/// Adds sums keyed by name.
pub fn merge_sums<T: Copy + Default + std::ops::AddAssign>(
    into: &mut BTreeMap<String, T>,
    from: &BTreeMap<String, T>,
) {
    for (name, value) in from {
        *into.entry(name.clone()).or_default() += *value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_the_best_hypothesis_holds_leads() {
        let mut tally = RankTally::default();
        tally.add(Some(LayerRank { rank: 1, shortfall: 0.0 }));
        assert_eq!((tally.leads, tally.behind), (1, 0));
    }

    #[test]
    fn a_chord_held_lower_is_behind_with_its_shortfall() {
        let mut tally = RankTally::default();
        tally.add(Some(LayerRank { rank: 3, shortfall: 1.5 }));
        assert_eq!((tally.behind, tally.behind_rank, tally.behind_shortfall), (1, 3, 1.5));
    }

    #[test]
    fn a_chord_cut_at_proposal_is_not_counted_as_never_held() {
        let mut tally = AbsenceTally::default();
        tally.add(MissingReason::OutsideBeam(Absence::CutAtProposal));
        assert_eq!((tally.cut_at_proposal, tally.never_held), (1, 0));
    }
}
