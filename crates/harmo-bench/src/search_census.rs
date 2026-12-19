//! A census of what the search holds after each slice: how many hypotheses, in how many keys,
//! and how their latest readings are heard.

use super::runner::PieceResult;
use harmo::engine::layers::ranking::Ranking;
use harmo::engine::layers::{Layers, Store};
use harmo::engine::model::{Category, ChordHypothesisId, Function, KeyHypothesisId};
use harmo::pitch::pitch_class;
use harmo::theory::key::{Key, Mode};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub mod repeats;

use repeats::{Repeats, count_repeats};

type KeyStore = Store<Function, ChordHypothesisId>;

/// What the search held after each slice, summed over slices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchCensus {
    pub slices: u64,
    /// The key hypotheses held.
    pub beam: HeldCensus,
    pub chord_beam: u64,
    /// The key hypotheses that repeat the labels of another.
    #[serde(default)]
    pub repeats_in_beam: Repeats,
}

/// One group of key hypotheses held after each slice, summed over slices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HeldCensus {
    pub held: u64,
    /// Distinct keys held in the group.
    pub keys: u64,
    /// Hypotheses whose latest reading is applied, borrowed or chromatic in a key
    /// that the segment before it is not in, or that follows no segment.
    pub unprepared: u64,
    /// Hypotheses whose key is neither the best hypothesis's, closely related to it, nor its parallel key.
    pub remote: u64,
    /// Hypotheses by the category of their latest reading: diatonic, mixture, chromatic, applied.
    pub by_category: [u64; 4],
}

/// Counts what the search held after every slice of an analysis.
pub fn take_census(layers: &Layers) -> SearchCensus {
    let mut census = SearchCensus::default();
    for slice in 0..layers.key.slice_starts.len() {
        let Some(beam) = layers.key.ranking(slice) else { continue };
        census.add_slice(&layers.key, beam);
        census.chord_beam += layers.chord.ranking(slice).map_or(0, |r| r.len()) as u64;
    }
    census.repeats_in_beam = count_repeats(layers);
    census
}

impl SearchCensus {
    fn add_slice(&mut self, store: &KeyStore, beam: Ranking<Function>) {
        let Some(best) = beam.iter().next() else { return };
        let best_key = store.get(best).unit.key;
        self.slices += 1;
        self.beam.add_slice(store, beam, best_key);
    }

    pub fn sum(&mut self, other: &SearchCensus) {
        self.slices += other.slices;
        self.beam.sum(&other.beam);
        self.chord_beam += other.chord_beam;
        self.repeats_in_beam.sum(&other.repeats_in_beam);
    }
}

impl HeldCensus {
    fn add_slice(&mut self, store: &KeyStore, group: Ranking<Function>, best_key: Key) {
        let mut keys = HashSet::new();
        for id in group.iter() {
            let hypothesis = store.get(id);
            let function = hypothesis.unit;
            keys.insert(function.key);
            self.held += 1;
            self.by_category[function.category as usize] += 1;
            self.unprepared += is_unprepared(store, function, hypothesis.previous) as u64;
            self.remote += is_remote(best_key, function.key) as u64;
        }
        self.keys += keys.len() as u64;
    }

    fn sum(&mut self, other: &HeldCensus) {
        self.held += other.held;
        self.keys += other.keys;
        self.unprepared += other.unprepared;
        self.remote += other.remote;
        self.by_category.iter_mut().zip(other.by_category).for_each(|(sum, count)| *sum += count);
    }
}

/// Whether a reading is applied, borrowed or chromatic in a key that the segment before is not in, or after none.
fn is_unprepared(store: &KeyStore, function: Function, previous: KeyHypothesisId) -> bool {
    function.category != Category::Diatonic
        && (previous == KeyHypothesisId::NONE || store.get(previous).unit.key != function.key)
}

/// Whether `other` is neither `key`, a key whose signature differs from it by one accidental at most,
/// nor its parallel key.
fn is_remote(key: Key, other: Key) -> bool {
    let (tonic, other_tonic) = (pitch_class(key.tonic) as usize, pitch_class(other.tonic) as usize);
    let fifths = |tonic: usize, mode: Mode| match mode {
        Mode::Major => tonic * 7 % 12,
        Mode::Minor => (tonic + 3) * 7 % 12,
    };
    let distance = (fifths(tonic, key.mode) + 12 - fifths(other_tonic, other.mode)) % 12;
    tonic != other_tonic && !matches!(distance, 0 | 1 | 11)
}

/// Prints, for each set named, what the search held per slice, averaged over the set's slices.
pub fn print_census(results: &[PieceResult], sets: &[String]) {
    for set in sets {
        let mut census = SearchCensus::default();
        let members = results.iter().filter(|r| r.sets.contains(set));
        members.for_each(|r| census.sum(&r.timing.census));
        print_set(set, &census);
    }
}

fn print_set(set: &str, census: &SearchCensus) {
    let per_slice = |sum: u64| sum as f64 / census.slices.max(1) as f64;
    let beam = &census.beam;
    let share =
        |part: fn(&HeldCensus) -> u64| format!("{:.1}", 100.0 * part(beam) as f64 / beam.held.max(1) as f64);
    let categories = |group: &HeldCensus| {
        let shares = group.by_category.map(|n| format!("{:.1}", 100.0 * n as f64 / group.held.max(1) as f64));
        shares.join("/")
    };
    println!("\nsearch held per slice, {set}:");
    println!(
        "  key hypotheses {:.1}; chord hypotheses {:.1}; distinct keys {:.1}",
        per_slice(beam.held),
        per_slice(census.chord_beam),
        per_slice(beam.keys)
    );
    let repeats = &census.repeats_in_beam;
    println!(
        "  repeating another's label at every slice: {:.2}; of these, with the same segments: {:.2}",
        per_slice(repeats.same_labels),
        per_slice(repeats.same_segments)
    );
    println!("  not diatonic, in a key the segment before is not in (%): {}", share(|g| g.unprepared));
    println!("  in a key neither the best's, closely related nor parallel (%): {}", share(|g| g.remote));
    println!("  by category, diatonic/mixture/chromatic/applied (%): {}", categories(beam));
}

#[cfg(test)]
#[path = "search_census_tests.rs"]
mod tests;
