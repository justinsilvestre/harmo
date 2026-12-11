//! The estimate of how much of the music is wrong, from the judged sample of practical verdicts.
//!
//! `tools/practical/estimate.py` computes it from the judges' verdicts and writes it to a file,
//! which `harmo results` reads. It is an estimate by judges and not a measurement of the run.

use serde::Deserialize;
use std::path::Path;

/// Where `tools/practical/estimate.py` writes the estimate.
pub const ESTIMATE_PATH: &str = "tools/practical/estimate.json";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct JudgedEstimate {
    /// The set that the sample was drawn from.
    pub set: String,
    /// The places judged and the verdicts given on them.
    pub places: usize,
    pub judgements: usize,
    /// The share of the set's music that the judges call wrong, in percent, with its 95% interval.
    pub wrong: f64,
    pub low: f64,
    pub high: f64,
    /// Among the places that earlier surveys had judged and the same judges judged again:
    /// how many those surveys called wrong, and how many of these the judges also called wrong.
    pub earlier_wrong: usize,
    pub confirmed: usize,
    /// The estimate scaled to the earlier surveys' standard: `wrong` times `earlier_wrong` over `confirmed`.
    pub stricter_wrong: f64,
}

/// Reads the estimate, or returns `None` where the file is missing or does not parse.
pub fn load(path: &Path) -> Option<JudgedEstimate> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_gives_no_estimate() {
        assert_eq!(load(Path::new("no-such-file.json")), None);
    }
}
