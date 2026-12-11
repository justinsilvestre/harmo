//! The line that `analyze` prints under a span whose key is open between two keys.

use harmo::engine::trace::difference::RuleDifference;
use harmo::output::key::status::KeyStatusOutput;

/// The most rules named on each side of the line.
const RULES_PER_KEY: usize = 3;

/// Describes an open key for a student: the rivalry, the two readings, their score gap,
/// where they part, and the rules that favour each key, naming first the key of the span's reading.
/// Returns `None` when the key is settled.
pub fn key_status_line(status: &KeyStatusOutput, span_key: &str) -> Option<String> {
    let rival = status.rival.as_ref().filter(|_| status.open)?;
    let (leader, other) = ((&status.leading_reading, 1.0), (&rival.reading, -1.0));
    let sides = if rival.key == span_key { [other, leader] } else { [leader, other] };
    let since = rival.parted_measure.as_ref().map(|m| format!(" since m{m}")).unwrap_or_default();
    let mut line = format!(
        "key open, {}: {} in {}, or {} in {} ({:.1} apart{since})",
        rival.rivalry.name(),
        sides[0].0.figure,
        sides[0].0.key,
        sides[1].0.figure,
        sides[1].0.key,
        rival.score_gap,
    );
    for (reading, sign) in sides {
        if let Some(rules) = favouring_rules(&rival.evidence, sign) {
            line += &format!("; for {}: {rules}", reading.key);
        }
    }
    Some(line)
}

/// Lists the largest rules whose difference has the sign of `sign`, or `None` when there are none.
fn favouring_rules(evidence: &[RuleDifference], sign: f32) -> Option<String> {
    let rules: Vec<String> = evidence
        .iter()
        .filter(|d| d.amount * sign > 0.0)
        .take(RULES_PER_KEY)
        .map(|d| format!("{} {:.2}", d.rule, d.amount.abs()))
        .collect();
    (!rules.is_empty()).then(|| rules.join(", "))
}
