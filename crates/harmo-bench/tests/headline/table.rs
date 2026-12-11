use harmo_bench::bootstrap::Interval;
use harmo_bench::headline::table::*;

#[test]
fn a_change_is_written_with_its_interval() {
    let interval = Interval { change: 2.1, low: 1.3, high: 2.94 };
    assert_eq!(interval_cell(&interval, 1), "+2.1 [+1.3, +2.9]");
}

#[test]
fn a_change_that_rounds_to_zero_has_no_sign() {
    let interval = Interval { change: -0.01, low: 0.0, high: 0.0 };
    assert_eq!(interval_cell(&interval, 1), "0.0 [0.0, 0.0]");
}

#[test]
fn cells_are_aligned_to_the_right_under_their_columns() {
    let mut table = Table::new("tune", vec!["right".into()]);
    table.row("after", vec!["7.5".into()]);
    assert_eq!(table.render(), "tune    right\nafter     7.5\n");
}
