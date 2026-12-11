//! Groups per-frame records into spans of consecutive frames with the same value.

/// Consecutive frames that share a value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span<T> {
    pub start: usize,
    pub frames: usize,
    pub value: T,
}

/// Groups (frame, value) records, sorted by frame, into spans of adjacent frames with equal values.
pub fn group_spans<T: PartialEq + Copy>(records: &[(usize, T)]) -> Vec<Span<T>> {
    let mut spans: Vec<Span<T>> = Vec::new();
    for &(frame, value) in records {
        match spans.last_mut() {
            Some(span) if span.start + span.frames == frame && span.value == value => span.frames += 1,
            _ => spans.push(Span { start: frame, frames: 1, value }),
        }
    }
    spans
}
