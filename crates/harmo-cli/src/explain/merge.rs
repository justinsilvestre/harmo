//! Why an interpretation that held a reading did not hear the new chord that began where it was dropped:
//! the search opens a new chord only after the interpretation that leads into it best, so the interpretation
//! that held the reading could only hear its own chord go on over the new music.

use crate::explain::moment::Moment;
use crate::explain::unheld::PlaceOutput;
use harmo::engine::finding::Finding;
use harmo::engine::history::segment_at;
use harmo::engine::model::{KeyHypothesisId, KeySegment};
use harmo::engine::path::segments_of;
use harmo::engine::search::pruning::Pruned;
use harmo::engine::trace::lead_in::trace_lead_in_difference;
use harmo::engine::trace::{trace_findings, trace_opening_findings};
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_holders;
use harmo::output::analysis::{ReadingOutput, reading_output};
use harmo::output::revision::{RevisionRule, with_findings};
use harmo::theory::label::Label;
use serde::Serialize;

/// Where a new chord began after another interpretation than the one that held the reading.
#[derive(Serialize)]
pub struct MergeOutput {
    /// Where the new chord began.
    pub time: f64,
    pub measure: String,
    /// The new chord as the interpretation ranked first there heard it.
    pub opened: ReadingOutput,
    /// How the interpretation that the new chord began after heard the moment.
    pub after: ReadingOutput,
    /// How far the lead-in into the new chord of the interpretation that held the reading fell below
    /// that of the interpretation it began after.
    pub gap: f32,
    /// Each rule's share of that gap, positive where it favours the interpretation the new chord began
    /// after, with what it found in that one (`to`) and in the one that held the reading (`from`).
    pub rules: Vec<RevisionRule>,
}

impl Moment<'_> {
    /// Describes how a new chord began at `slice` after another interpretation than `holder`, held on the
    /// slice before, as `opened_without` finds it.
    pub fn merge(&self, slice: usize, holder: KeyHypothesisId) -> Option<MergeOutput> {
        self.merged_into(self.opened_without(slice, holder)?, holder)
    }

    /// Describes how the new segment that `opened` begins followed another interpretation than `holder`,
    /// held on the slice before it.
    pub fn merged_into(&self, opened: KeyHypothesisId, holder: KeyHypothesisId) -> Option<MergeOutput> {
        let (analysis, slices, rules) = (&self.search.analysis, &self.search.slices, &self.search.rules);
        let layers = &analysis.layers;
        let slice = layers.segment(opened).heard.start as usize;
        let parent = layers.key.get(opened).previous;
        let differences = trace_lead_in_difference(analysis, slices, rules, (opened, holder));
        let findings = (
            self.lead_in_findings(opened, (parent, holder)),
            self.lead_in_findings(opened, (holder, parent)),
        );
        let PlaceOutput { time, measure } = self.place(slice);
        Some(MergeOutput {
            time,
            measure,
            opened: heard_as(layers.segment(opened)),
            after: heard_as(segment_at(analysis, parent, self.at)?),
            gap: differences.iter().map(|d| d.amount).sum(),
            rules: with_findings(differences, findings),
        })
    }

    /// For a reading wanted that is offered from a hearing merged away where a new chord began since the
    /// moment, how that new chord followed another interpretation.
    pub fn merged_offer(&self, wanted: &dyn Fn(&Label) -> bool) -> Option<MergeOutput> {
        let search = self.search;
        let heard = Heard::at(&search.analysis, &search.slices, self.at, search.config.offers.offer_lag);
        let pool = OfferPool::heard(&heard)?;
        let offered = offered_holders(&heard, &pool, &search.config.offers);
        let (holder, _) = offered.into_iter().find(|(h, label)| pool.is_merged(*h) && wanted(label))?;
        self.merged_into(pool.merged_at(holder)?, holder)
    }

    /// Returns the interpretation ranked first after `slice` when it begins a new segment there after
    /// another interpretation than `holder`, held in the beam on the slice before, and no segment that begins
    /// there, kept or dropped, follows `holder`. An interpretation held beside the beam is left out, since
    /// new segments beside the beam open after the best of those beside it.
    pub fn opened_without(&self, slice: usize, holder: KeyHypothesisId) -> Option<KeyHypothesisId> {
        let analysis = &self.search.analysis;
        let in_beam = analysis.layers.key.ranking(slice.checked_sub(1)?)?.iter().any(|h| h == holder);
        let opened = analysis.layers.key.ranking(slice)?.first().filter(|_| in_beam)?;
        let opens_after_holder =
            |pruned: &Pruned| pruned.parent == holder && pruned.segment.heard.start as usize == slice;
        let holder_opened =
            analysis.pruned.get(slice).is_some_and(|dropped| dropped.iter().any(opens_after_holder));
        let opens_here = analysis.layers.segment(opened).heard.start as usize == slice;
        let after_other = analysis.layers.key.get(opened).previous != holder;
        (opens_here && after_other && !holder_opened).then_some(opened)
    }

    /// What the rules found in the lead-in of `side` into the segment that `opened` begins: in the segments
    /// of `side` that `other` does not share, and in the move from `side` to the new segment.
    fn lead_in_findings(
        &self,
        opened: KeyHypothesisId,
        (side, other): (KeyHypothesisId, KeyHypothesisId),
    ) -> Vec<Finding> {
        let (analysis, slices, rules) = (&self.search.analysis, &self.search.slices, &self.search.rules);
        let paths = [segments_of(analysis, slices, side), segments_of(analysis, slices, other)];
        let shared = paths[0].iter().zip(&paths[1]).take_while(|(a, b)| a.hypothesis == b.hypothesis).count();
        let own = paths[0].iter().skip(shared).flat_map(|segment| {
            trace_findings(&analysis.layers, (slices, segment.slices), rules, segment.hypothesis)
        });
        let start = analysis.layers.segment(opened).heard.start as usize;
        let span = (start, start + 1);
        own.chain(trace_opening_findings(&analysis.layers, (slices, span), rules, (side, opened))).collect()
    }
}

fn heard_as(segment: KeySegment) -> ReadingOutput {
    reading_output(&segment.label(), segment.function.category)
}
