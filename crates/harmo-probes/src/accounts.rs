//! What it costs to explain a whole piece in one process: the time and memory to give the full account, of its chord and
//! of its key, of every reading offered at every moment, beside those of the search.

use harmo::account::ChordAccounts;
use harmo::considered::considered;
use harmo::engine::key::account::KeyAccounts;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use serde::Serialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

/// What it cost to explain one piece.
#[derive(Debug, Default, Serialize)]
pub struct Cost {
    pub piece: String,
    pub slices: usize,
    /// The moments explained: all, unless the memory allowed ran out.
    pub moments: usize,
    pub readings: usize,
    /// The accounts that failed, since a step called again didn't give what the search stored.
    pub failed: usize,
    /// A number made from all the accounts, the same in two runs that tell the same.
    pub told: u64,
    pub search_seconds: f64,
    /// The time to find what is offered at each moment, which an analysis does without any account, and then to give the
    /// accounts of the chords and of the keys.
    pub offer_seconds: f64,
    pub chord_seconds: f64,
    pub key_seconds: f64,
    /// The most that the accounts of one moment took, and its slice.
    pub most_seconds: f64,
    pub slowest: usize,
    /// The gigabytes that the process held before the search, after it, and after the last moment, and the most at a time.
    pub gb_before: f64,
    pub gb_searched: f64,
    pub gb_after: f64,
    pub gb_most: f64,
}

/// Explains every moment of a piece, given by its name and slices, in order. With `refused` it explains also the readings
/// that were considered and not offered, which are those that `harmo table` shows. It stops once the process holds `most_gb`.
pub fn probe(
    (id, slices): (&str, &[Slice]),
    (rules, offers): (&RuleSet, &OfferConfig),
    (refused, most_gb): (bool, f64),
) -> Cost {
    let mut offers = offers.clone();
    offers.engine.record_decisions = refused;
    let gb_before = gigabytes("VmRSS");
    let start = Instant::now();
    let analysis = analyze(slices, rules, &offers.engine);
    let mut cost = Cost {
        piece: id.to_string(),
        slices: slices.len(),
        search_seconds: start.elapsed().as_secs_f64(),
        gb_before,
        gb_searched: gigabytes("VmRSS"),
        ..Cost::default()
    };
    let mut told = DefaultHasher::new();
    let keys = KeyAccounts::new(&analysis.layers, slices);
    let again = SlicesAgain::new(&analysis.layers, slices, (rules, &offers.engine));
    for at in 0..slices.len() {
        if gigabytes("VmRSS") > most_gb {
            break;
        }
        cost.moments += 1;
        let heard = Heard::at(&analysis, slices, at, offers.offer_lag);
        let asked: Vec<Label> = match refused {
            true => {
                let rows = considered(&heard, rules, &offers, &[]);
                rows.iter().filter(|row| row.was_held(at)).map(|row| row.reading).collect()
            }
            false => Vec::new(),
        };
        let start = Instant::now();
        let accounts = ChordAccounts::new(&heard, &offers, (&keys, &again));
        cost.offer_seconds += start.elapsed().as_secs_f64();
        let start = Instant::now();
        let readings = match refused {
            true => asked,
            false => accounts.offered().map(|given| given.label()).collect(),
        };
        let chords: Vec<_> = readings.into_iter().map(|reading| accounts.of(reading)).collect();
        let by_chords = start.elapsed().as_secs_f64();
        let mut by_keys = 0.0;
        for account in chords {
            cost.readings += 1;
            let Ok(account) = account else {
                cost.failed += 1;
                continue;
            };
            let start = Instant::now();
            let standings = keys.of(&account.given, account.reading.key.tonic);
            by_keys += start.elapsed().as_secs_f64();
            cost.failed += usize::from(standings.is_err());
            format!("{account:?} {standings:?}").hash(&mut told);
        }
        cost.chord_seconds += by_chords;
        cost.key_seconds += by_keys;
        if by_chords + by_keys > cost.most_seconds {
            (cost.most_seconds, cost.slowest) = (by_chords + by_keys, at);
        }
    }
    cost.told = told.finish();
    (cost.gb_after, cost.gb_most) = (gigabytes("VmRSS"), gigabytes("VmHWM"));
    cost
}

/// The memory of the process, as Linux gives it under this name, or 0 on another system.
fn gigabytes(name: &str) -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
    let kilobytes = line.and_then(|line| line.split_whitespace().next()?.parse::<f64>().ok());
    kilobytes.unwrap_or(0.0) / (1024.0 * 1024.0)
}
