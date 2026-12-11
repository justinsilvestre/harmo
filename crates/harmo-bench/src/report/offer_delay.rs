//! Prints how soon after each expert label begins the engine first offers its reading.

use crate::offer::delay::DelaySummary;
use crate::report::SetRecord;

/// Prints, for each set, one line for each layer: the median delay in quarter notes
/// and the shares of labels offered within a beat, within a bar and not offered, in percentages.
pub fn print_offer_delays(sets: &[SetRecord]) {
    println!(
        "\n{:<28} {:<5} {:>6} {:>13} {:>12} {:>11}",
        "offer delay (quarters, %)", "layer", "median", "within a beat", "within a bar", "not offered"
    );
    for set in sets {
        for summary in set.offer_delays.iter().flatten() {
            println!("{:<28} {}", set.name, delay_cells(summary));
        }
    }
}

fn delay_cells(summary: &DelaySummary) -> String {
    let median = summary.median.map_or(String::new(), |m| format!("{m:.2}"));
    format!(
        "{:<5} {median:>6} {:>13.1} {:>12.1} {:>11.1}",
        summary.layer,
        100.0 * summary.within_beat,
        100.0 * summary.within_bar,
        100.0 * summary.not_offered
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gives_the_median_and_the_shares_in_percentages() {
        let summary = DelaySummary {
            layer: "key".into(),
            labels: 4,
            median: Some(0.5),
            within_beat: 0.5,
            within_bar: 0.75,
            within_two_bars: 0.75,
            not_offered: 0.25,
        };
        assert_eq!(
            delay_cells(&summary),
            format!("key {:>8} {:>13} {:>12} {:>11}", "0.50", "50.0", "75.0", "25.0")
        );
    }
}
