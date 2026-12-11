//! Describes what each phrase rule found about a phrase ending and the phrase it closes, for traces.

use super::Finding;
use super::division::Phrasing;
use super::rules::{CADENCE, FERMATA, GAP, LATER_ENDING, LENGTH, PARALLELISM, PIECE_END};
use super::score::{PIECE_END as PIECE_END_SCORE, cadence_score, gap_score, length_score, parallelism_score};

/// Returns the findings for the phrase that ends at candidate `to`, begun after `from`,
/// whose previous phrase ended at `before`.
pub fn findings(
    phrasing: &Phrasing,
    before: Option<Option<usize>>,
    from: Option<usize>,
    to: usize,
) -> Vec<Finding> {
    let mut found = ending_findings(phrasing, to);
    if phrasing.evidence.shape {
        found.extend(shape_findings(phrasing, before, from, to));
    }
    found
}

fn ending_findings(phrasing: &Phrasing, to: usize) -> Vec<Finding> {
    let (candidate, evidence, weights) = (&phrasing.candidates[to], phrasing.evidence, phrasing.weights);
    let mut found = Vec::new();
    if let Some(cadence) = candidate.cadence.filter(|_| evidence.cadences) {
        let score = cadence_score(candidate, evidence, weights);
        let text = format!("{} in {}", cadence.kind.abbreviation(), cadence.key.name());
        found.push(Finding { rule: CADENCE.id, found: text, score });
    }
    if evidence.fermatas && candidate.fermata_end.is_some() {
        found.push(Finding { rule: FERMATA.id, found: "fermata".into(), score: weights.fermata });
    }
    if evidence.gaps {
        let text = match candidate.gap {
            Some(gap) => format!(
                "gap {:.2}: next onset {:.2} later with {:.2} of rest, against a mean of {:.2} quarter notes",
                gap.score(),
                gap.onset_interval,
                gap.rest,
                gap.mean_interval
            ),
            None => "no melody note begins here".into(),
        };
        found.push(Finding { rule: GAP.id, found: text, score: gap_score(candidate, evidence, weights) });
    }
    if phrasing.last == Some(to) {
        found.push(Finding { rule: PIECE_END.id, found: "last note".into(), score: PIECE_END_SCORE });
    }
    found
}

fn shape_findings(
    phrasing: &Phrasing,
    before: Option<Option<usize>>,
    from: Option<usize>,
    to: usize,
) -> Vec<Finding> {
    let candidates = phrasing.candidates;
    let length = phrasing.length(from, candidates[to].time);
    let mut found = vec![Finding {
        rule: LENGTH.id,
        found: format!("phrase of {length:.2} quarter notes"),
        score: length_score(length, phrasing.weights),
    }];
    let start = phrasing.start(from, candidates[to].time);
    let previous = before.and_then(|before| phrasing.start(before, phrasing.time(from)));
    let time = candidates[to].time;
    let begins = phrasing.time(from);
    let mut skipped =
        phrasing.first_endings.iter().filter(|e| e.is_replaced_at(time) && begins < e.start + 1e-6);
    if let Some(ending) = skipped.next_back() {
        found.push(Finding {
            rule: LATER_ENDING.id,
            found: format!(
                "the ending at {:.2} follows the music before the first ending at {:.2}, in place of it",
                ending.later, ending.start
            ),
            score: 0.0,
        });
    }
    if let (Some(start), Some(previous)) = (start, previous) {
        found.push(Finding {
            rule: PARALLELISM.id,
            found: format!(
                "begins {:.2} quarter notes before a barline; the phrase before, {:.2}",
                start.before_barline, previous.before_barline
            ),
            score: parallelism_score(start, previous, phrasing.weights),
        });
    }
    found
}
