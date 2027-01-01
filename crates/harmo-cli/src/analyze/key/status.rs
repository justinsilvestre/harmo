//! The line that `analyze` prints under a span for which readings in two keys are offered.

use harmo::output::key::status::KeyStatusOutput;

/// Describes the two keys offered for a student: the rivalry, the two readings and where they part, naming first the
/// key of the span's reading. Returns `None` when the readings offered are all in one key.
pub fn key_status_line(status: &KeyStatusOutput, span_key: &str) -> Option<String> {
    let rival = status.rival.as_ref().filter(|_| status.open)?;
    let (leader, other) = (&status.leading_reading, &rival.reading);
    let sides = if rival.key == span_key { [other, leader] } else { [leader, other] };
    let since = rival.parted_measure.as_ref().map(|m| format!(" (since m{m})")).unwrap_or_default();
    Some(format!(
        "two keys offered, {}: {} in {}, or {} in {}{since}",
        rival.rivalry.name(),
        sides[0].figure,
        sides[0].key,
        sides[1].figure,
        sides[1].key,
    ))
}
