//! The time that the search spends on each layer's work.

use serde::Serialize;
use std::time::{Duration, Instant};

/// The part of the search that a stretch of time is spent on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SearchPart {
    /// Proposing chords, scoring them with the chord rules,
    /// and extending and opening chord hypotheses.
    Chord,
    /// Proposing readings in keys, scoring them with the key rules,
    /// choosing what each new reading opens after, and extending and opening key hypotheses.
    Key,
    /// Pruning, storing the kept hypotheses, and ranking those left at the end.
    Shared,
}

/// Seconds that one analysis spent on each part of the search. They add up to the whole search.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct SearchTiming {
    pub chord: f64,
    pub key: f64,
    pub shared: f64,
}

impl SearchTiming {
    pub fn total(&self) -> f64 {
        self.chord + self.key + self.shared
    }

    /// Adds another analysis's timing to this one.
    pub fn add(&mut self, other: &SearchTiming) {
        self.chord += other.chord;
        self.key += other.key;
        self.shared += other.shared;
    }

    /// Returns the share of the whole search that each part took: chord, key and shared.
    pub fn shares(&self) -> [f64; 3] {
        let total = self.total().max(f64::MIN_POSITIVE);
        [self.chord / total, self.key / total, self.shared / total]
    }
}

impl<'a> std::iter::Sum<&'a SearchTiming> for SearchTiming {
    fn sum<I: Iterator<Item = &'a SearchTiming>>(timings: I) -> SearchTiming {
        let mut sum = SearchTiming::default();
        timings.for_each(|timing| sum.add(timing));
        sum
    }
}

/// Measures the search in laps, each attributed to the part of the search that it ends.
pub struct Stopwatch {
    lap_started: Instant,
    spent: [Duration; 3],
}

impl Stopwatch {
    pub fn start() -> Stopwatch {
        Stopwatch { lap_started: Instant::now(), spent: [Duration::ZERO; 3] }
    }

    /// Attributes the time since the last lap, or since the start, to a part of the search.
    pub fn lap(&mut self, part: SearchPart) {
        let now = Instant::now();
        self.spent[part as usize] += now - self.lap_started;
        self.lap_started = now;
    }

    pub fn timing(&self) -> SearchTiming {
        let [chord, key, shared] = self.spent.map(|d| d.as_secs_f64());
        SearchTiming { chord, key, shared }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timing(chord: f64, key: f64, shared: f64) -> SearchTiming {
        SearchTiming { chord, key, shared }
    }

    #[test]
    fn a_lap_counts_only_for_its_part() {
        let mut stopwatch = Stopwatch::start();
        stopwatch.lap(SearchPart::Key);
        assert_eq!((stopwatch.timing().chord, stopwatch.timing().shared), (0.0, 0.0));
    }

    #[test]
    fn the_parts_add_up_to_the_time_since_the_start() {
        let started = Instant::now();
        let mut stopwatch = Stopwatch::start();
        [SearchPart::Chord, SearchPart::Key, SearchPart::Shared]
            .into_iter()
            .for_each(|part| stopwatch.lap(part));
        assert!(stopwatch.timing().total() <= started.elapsed().as_secs_f64());
    }

    #[test]
    fn timings_add_part_by_part() {
        let mut sum = timing(1.0, 2.0, 3.0);
        sum.add(&timing(0.5, 0.25, 0.125));
        assert_eq!(sum, timing(1.5, 2.25, 3.125));
    }

    #[test]
    fn a_sum_of_timings_adds_them_all() {
        let timings = [timing(1.0, 2.0, 3.0), timing(1.0, 1.0, 1.0)];
        assert_eq!(timings.iter().sum::<SearchTiming>(), timing(2.0, 3.0, 4.0));
    }

    #[test]
    fn shares_divide_the_whole_search() {
        assert_eq!(timing(1.0, 2.0, 1.0).shares(), [0.25, 0.5, 0.25]);
    }

    #[test]
    fn an_empty_timing_has_no_shares() {
        assert_eq!(SearchTiming::default().shares(), [0.0; 3]);
    }
}
