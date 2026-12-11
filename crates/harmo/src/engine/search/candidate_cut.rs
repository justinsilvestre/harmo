//! A record of the new readings that the limit on candidates drops at one slice
//! (see `Config::candidate_limit`), for explaining why a reading never entered the beam.

use crate::engine::model::Reading;
use crate::engine::search::proposals::Opening;

/// The new readings proposed at one slice, split by whether the limit on candidates kept them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CandidateCut {
    /// The readings kept, as candidates or as the rivals of candidates.
    pub kept: Vec<Reading>,
    /// The readings dropped.
    pub dropped: Vec<Reading>,
}

impl CandidateCut {
    pub fn of(kept: &[Opening], dropped: &[Opening]) -> CandidateCut {
        let readings = |openings: &[Opening]| openings.iter().map(|o| o.reading).collect();
        CandidateCut { kept: readings(kept), dropped: readings(dropped) }
    }

    /// Reports whether the limit dropped a reading that `matches` accepts and kept none that it accepts.
    pub fn drops(&self, matches: impl Fn(&Reading) -> bool) -> bool {
        self.dropped.iter().any(&matches) && !self.kept.iter().any(matches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::Function;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn reading(key: &str, root: &str) -> Reading {
        let key = Key::new(tpc_from_name(key).unwrap(), Mode::Major);
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        Reading { chord, function: Function::diatonic(key) }
    }

    fn cut() -> CandidateCut {
        CandidateCut { kept: vec![reading("C", "G")], dropped: vec![reading("G", "G"), reading("F", "F")] }
    }

    #[test]
    fn drops_a_key_that_only_dropped_readings_hold() {
        assert!(cut().drops(|r| r.function.key.tonic == tpc_from_name("F").unwrap()));
    }

    #[test]
    fn does_not_drop_a_chord_that_a_kept_reading_holds() {
        assert!(!cut().drops(|r| r.chord.root == tpc_from_name("G").unwrap()));
    }
}
