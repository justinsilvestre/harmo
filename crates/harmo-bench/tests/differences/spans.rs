use harmo_bench::differences::spans::*;

#[test]
fn adjacent_equal_frames_form_one_span() {
    assert_eq!(group_spans(&[(3, 'a'), (4, 'a')]), vec![Span { start: 3, frames: 2, value: 'a' }]);
}

#[test]
fn a_gap_between_frames_splits_the_span() {
    assert_eq!(group_spans(&[(3, 'a'), (5, 'a')]).len(), 2);
}

#[test]
fn a_new_value_splits_the_span() {
    assert_eq!(group_spans(&[(3, 'a'), (4, 'b')]).len(), 2);
}
