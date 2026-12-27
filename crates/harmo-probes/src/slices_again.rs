//! A check of the slices heard again (`engine::search::again`) on whole pieces: whether each gives what the search stored,
//! and decided the same of everything that the search let go; and how long it takes.

use harmo::engine::model::KeyHypothesisId;
use harmo::engine::parents::opens::OpensAfter;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::again::HeardAgain;
use harmo::engine::search::decisions::SliceDecisions;
use harmo::engine::search::taken::SlicesAgain;
use harmo::engine::search::{Config, analyze};
use harmo::score::slicing::Slice;
use serde::Serialize;
use std::time::Instant;

/// Whether what an explanation keeps of a slice gives the same of every reading proposed there and of every interpretation
/// dropped, also where it is asked only about some of the interpretations held before.
fn keeps(kept: &SlicesAgain, index: usize, again: &HeardAgain) -> bool {
    let Ok(taken) = kept.at(index) else { return false };
    let dropped = again.heard.dropped();
    let same_dropped = dropped.len() == taken.dropped().count()
        && dropped.iter().zip(taken.dropped()).all(|(dropped, gone)| {
            dropped.before().eq(gone.before.iter().copied())
                && (dropped.reading, dropped.start, dropped.why) == (gone.reading, gone.start, gone.why)
        });
    let of_some = |id: KeyHypothesisId| id == KeyHypothesisId::NONE || id.0.is_multiple_of(3);
    let same = |after: &dyn Fn(KeyHypothesisId) -> bool| {
        let Ok(openings) = kept.openings(index, after, |_| true) else { return false };
        let asked = |position: usize| after(again.exits.keys[position].hypothesis);
        let hypothesis = |position: usize| openings.exits.keys[position].hypothesis;
        let all = again.proposals.openings.iter().zip(&again.opens);
        all.len() == openings.decided.len()
            && all.zip(&openings.decided).all(|((opening, all), (other, some))| {
                let kept = all.kept.iter().filter(|(p, _)| asked(*p));
                let left_out = all.left_out.iter().filter(|(p, _)| asked(*p));
                opening.label() == other.label()
                    && kept
                        .map(|(p, why)| (again.exits.keys[*p].hypothesis, *why))
                        .eq(some.kept.iter().map(|(p, why)| (hypothesis(*p), *why)))
                    && left_out
                        .map(|(p, why)| (again.exits.keys[*p].hypothesis, *why))
                        .eq(some.left_out.iter().map(|(p, why)| (hypothesis(*p), *why)))
            })
    };
    let has_some = again.exits.keys.iter().any(|exit| of_some(exit.hypothesis));
    same_dropped && same(&|_| true) && (!has_some || same(&of_some))
}

/// What the check found in one piece.
#[derive(Debug, Default, Serialize)]
pub struct Checked {
    pub piece: String,
    pub slices: usize,
    /// The interpretations that the search stored.
    pub hypotheses: usize,
    /// The interpretations that were proposed and dropped, and the new readings proposed.
    pub dropped: usize,
    pub openings: usize,
    /// How often it was decided whether a new reading opens after an interpretation, in the piece and at most at a slice.
    pub decisions: usize,
    pub most_decisions: usize,
    /// The most bytes that the decisions of one slice take, with their reasons.
    pub most_bytes: usize,
    /// The slices that don't give what the search stored, each with what differs.
    pub differ: Vec<String>,
    /// The slices that decided otherwise of what the search let go.
    pub dropped_differ: Vec<usize>,
    /// The slices for which what an explanation keeps (`SlicesAgain`) gives other decisions than the slice heard again.
    pub kept_differ: Vec<usize>,
    /// The bytes stored for what every history heard of the keys.
    pub bytes_keys_heard: usize,
    pub search_seconds: f64,
    /// The time to hear every slice again, and the most that one took.
    pub again_seconds: f64,
    pub most_seconds: f64,
    /// The slice of that one.
    pub slowest: usize,
}

/// Checks a piece, given by its name and slices. The slices are heard again from the last to the first, so that none is
/// helped by the one before it.
pub fn probe((id, slices): (&str, &[Slice]), (rules, config): (&RuleSet, &Config)) -> Checked {
    let config = Config { record_decisions: true, ..config.clone() };
    let start = Instant::now();
    let analysis = analyze(slices, rules, &config);
    let layers = &analysis.layers;
    let mut checked = Checked {
        piece: id.to_string(),
        slices: slices.len(),
        hypotheses: layers.key.len(),
        bytes_keys_heard: layers.keys_heard.iter().map(|heard| heard.size()).sum(),
        search_seconds: start.elapsed().as_secs_f64(),
        ..Checked::default()
    };
    let kept = SlicesAgain::new(layers, slices, (rules, &config));
    for index in (0..slices.len()).rev() {
        let start = Instant::now();
        let again = HeardAgain::at((layers, slices), index, (rules, &config));
        let seconds = start.elapsed().as_secs_f64();
        checked.again_seconds += seconds;
        if seconds > checked.most_seconds {
            (checked.most_seconds, checked.slowest) = (seconds, index);
        }
        let again = match again {
            Ok(again) => again,
            Err(differs) => {
                checked.differ.push(differs.to_string());
                continue;
            }
        };
        let decided = SliceDecisions::again(&again);
        checked.dropped += decided.dropped.len();
        checked.openings += decided.openings.len();
        let decisions = again.opens.len() * again.exits.keys.len();
        checked.decisions += decisions;
        checked.most_decisions = checked.most_decisions.max(decisions);
        let bytes =
            |opens: &OpensAfter| size_of_val(opens.kept.as_slice()) + size_of_val(opens.left_out.as_slice());
        checked.most_bytes = checked.most_bytes.max(again.opens.iter().map(bytes).sum());
        if decided != analysis.decisions[index] {
            checked.dropped_differ.push(index);
        }
        if !keeps(&kept, index, &again) {
            checked.kept_differ.push(index);
        }
    }
    checked
}
