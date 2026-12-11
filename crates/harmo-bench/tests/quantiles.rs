use harmo_bench::quantiles::*;

#[test]
fn the_median_of_an_even_count_lies_between_the_middle_two() {
    assert_eq!(quantiles(&[4.0, 1.0, 2.0, 3.0]).unwrap().values[2], 2.5);
}

#[test]
fn the_tenth_percentile_interpolates_between_neighbours() {
    assert_eq!(quantiles(&[0.0, 10.0]).unwrap().values[0], 1.0);
}

#[test]
fn the_largest_value_is_kept() {
    assert_eq!(quantiles(&[3.0, 7.0, 5.0]).unwrap().max, 7.0);
}

#[test]
fn no_values_have_no_quantiles() {
    assert_eq!(quantiles(&[]), None);
}
