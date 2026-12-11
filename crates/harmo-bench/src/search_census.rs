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
    /// The key hypotheses in the beam.
    pub beam: HeldCensus,
    /// The key hypotheses held beside the beam, at another level of detail.
    pub beside: HeldCensus,
    /// Distinct keys held in the beam and beside it together.
    pub keys: u64,
    pub chord_beam: u64,
    pub chord_beside: u64,
    /// The key hypotheses in the beam that repeat the labels of another in the beam.
    #[serde(default)]
    pub repeats_in_beam: Repeats,
    /// The key hypotheses in the beam or beside it that repeat the labels of another in either.
    #[serde(default)]
    pub repeats_held: Repeats,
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
        let (beam, beside) = (layers.key.ranking(slice), layers.key.detail(slice));
        let (Some(beam), Some(beside)) = (beam, beside) else { continue };
        census.add_slice(&layers.key, beam, beside);
        census.chord_beam += layers.chord.ranking(slice).map_or(0, |r| r.len()) as u64;
        census.chord_beside += layers.chord.detail(slice).map_or(0, |r| r.len()) as u64;
    }
    (census.repeats_in_beam, census.repeats_held) = count_repeats(layers);
    census
}

impl SearchCensus {
    fn add_slice(&mut self, store: &KeyStore, beam: Ranking<Function>, beside: Ranking<Function>) {
        let Some(best) = beam.iter().next() else { return };
        let best_key = store.get(best).unit.key;
        self.slices += 1;
        self.beam.add_slice(store, beam, best_key);
        self.beside.add_slice(store, beside, best_key);
        let keys: HashSet<Key> = beam.iter().chain(beside.iter()).map(|h| store.get(h).unit.key).collect();
        self.keys += keys.len() as u64;
    }

    pub fn sum(&mut self, other: &SearchCensus) {
        self.slices += other.slices;
        self.beam.sum(&other.beam);
        self.beside.sum(&other.beside);
        self.keys += other.keys;
        self.chord_beam += other.chord_beam;
        self.chord_beside += other.chord_beside;
        self.repeats_in_beam.sum(&other.repeats_in_beam);
        self.repeats_held.sum(&other.repeats_held);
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
    let (beam, beside) = (&census.beam, &census.beside);
    let share = |part: fn(&HeldCensus) -> u64| {
        let of = |group: &HeldCensus| 100.0 * part(group) as f64 / group.held.max(1) as f64;
        format!("{:.1} in the beam, {:.1} beside it", of(beam), of(beside))
    };
    let categories = |group: &HeldCensus| {
        let shares = group.by_category.map(|n| format!("{:.1}", 100.0 * n as f64 / group.held.max(1) as f64));
        shares.join("/")
    };
    println!("\nsearch held per slice, {set}:");
    println!(
        "  key hypotheses {:.1} in the beam, {:.1} beside it; chord hypotheses {:.1} in the beam, {:.1} beside it",
        per_slice(beam.held),
        per_slice(beside.held),
        per_slice(census.chord_beam),
        per_slice(census.chord_beside)
    );
    println!(
        "  distinct keys {:.1} in the beam, {:.1} beside it, {:.1} in all",
        per_slice(beam.keys),
        per_slice(beside.keys),
        per_slice(census.keys)
    );
    let (in_beam, held) = (&census.repeats_in_beam, &census.repeats_held);
    println!(
        "  repeating another's label at every slice: {:.2} in the beam, {:.2} in the beam and beside it; \
         of these, with the same segments: {:.2} and {:.2}",
        per_slice(in_beam.same_labels),
        per_slice(held.same_labels),
        per_slice(in_beam.same_segments),
        per_slice(held.same_segments)
    );
    println!("  not diatonic, in a key the segment before is not in (%): {}", share(|g| g.unprepared));
    println!("  in a key neither the best's, closely related nor parallel (%): {}", share(|g| g.remote));
    println!(
        "  by category, diatonic/mixture/chromatic/applied (%): {} in the beam, {} beside it",
        categories(beam),
        categories(beside)
    );
}

#[cfg(test)]
#[path = "search_census_tests.rs"]
mod tests;
