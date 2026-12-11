//! Judgments that wait on music not yet heard.
//!
//! A rule often has to judge something before the music that settles it has been heard:
//! whether a key area will be confirmed by a cadence, or whether a chord change heard on a single line
//! will be borne out by the line. It counts a share of the judgment as the judgment is made, under what
//! is known so far, and adds the difference when the matter settles. The earlier score is never
//! rewritten, since the search has already compared readings by it.
//!
//! A rule that judges this way hooks in where the judgment is made and where it settles,
//! reads what it waits on from the memory, and takes the share from its `provisional_share` parameter.

use super::rule::Param;

/// How much of a judgment counts before the matter it waits on settles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Provisional {
    share: f32,
}

impl Provisional {
    /// Reads the share from a rule's `provisional_share` parameter.
    pub fn from_param(param: &Param, params: &[f64]) -> Provisional {
        Provisional { share: param.read(params) as f32 }
    }

    /// Returns the score counted as the judgment is made, where `value` is what the judgment scores
    /// if the outcome bears it out in full.
    pub fn counted(self, value: f32) -> f32 {
        self.share * value
    }

    /// Returns the score added when the judgment settles, where the outcome withdraws the share `withdrawn`
    /// of `value`: 0 bears the judgment out in full, 1 withdraws it entirely.
    pub fn settled(self, value: f32, withdrawn: f32) -> f32 {
        ((1.0 - self.share) - withdrawn) * value
    }
}

/// Returns the parameter that sets how much of a rule's judgment counts before it settles.
pub const fn share_param(index: usize, default: f64, provenance: &'static str) -> Param {
    Param { index, name: "provisional_share", default, unit: "fraction of the judgment", provenance }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half() -> Provisional {
        Provisional { share: 0.5 }
    }

    #[test]
    fn a_judgment_borne_out_counts_in_full() {
        assert_eq!(half().counted(-1.0) + half().settled(-1.0, 0.0), -1.0);
    }

    #[test]
    fn a_judgment_withdrawn_counts_nothing() {
        assert_eq!(half().counted(-1.0) + half().settled(-1.0, 1.0), 0.0);
    }

    #[test]
    fn a_judgment_partly_withdrawn_counts_the_rest() {
        let full = Provisional { share: 1.0 };
        assert_eq!(full.counted(-1.0) + full.settled(-1.0, 0.25), -0.75);
    }
}
