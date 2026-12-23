//! Rules that read a six-four over the dominant also as the dominant it delays.

use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};

pub(crate) const CADENTIAL_SIX_FOUR: Citation = Citation {
    source: KOSTKA_PAYNE_ALMEN_2023,
    locator: "p. 135 (the cadential I64 does not represent a tonic triad, and some label it as the V it \
              delays, V 6/4–5/3)",
};

pub const RULES: &[Rule] = &[Rule {
    id: "chord.propose_cadential_dominant",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Chord,
    summary: "Where a slice sounds only a six-four (the bass with a perfect fourth above it, and \
                  perhaps a sixth), also propose the major triad and the dominant seventh chord on the \
                  bass. A cadential six-four delays the dominant on its bass, and it can be labeled as \
                  that dominant, with its sixth and fourth resolving to the fifth and third.",
    citations: &[CADENTIAL_SIX_FOUR],
    principles: &[],
    explainers: &[],
    params: &[],
    hooks: &[Hook::Chord(ChordHook::Propose(propose_cadential_dominant))],
}];

/// A perfect fourth above a pitch, on the line of fifths.
const FOURTH: Tpc = -1;
/// A major and a minor sixth above a pitch, on the line of fifths.
const SIXTHS: [Tpc; 2] = [3, -4];

/// Returns the slice's bass if the slice sounds only that bass, a perfect fourth above it,
/// and perhaps a sixth above it.
pub fn six_four_bass(slice: &Slice) -> Option<Tpc> {
    let bass = slice.bass()?.tpc;
    let fits = |tpc: Tpc| tpc == bass || tpc == bass + FOURTH || SIXTHS.iter().any(|&s| tpc == bass + s);
    let has_fourth = slice.notes.iter().any(|note| note.tpc == bass + FOURTH);
    (has_fourth && slice.notes.iter().all(|note| fits(note.tpc))).then_some(bass)
}

fn propose_cadential_dominant(slices: &[Slice], index: usize, _: &[f64]) -> Vec<Chord> {
    let Some(bass) = six_four_bass(&slices[index]) else {
        return vec![];
    };
    vec![Chord::new(bass, Quality::Major), Chord::new(bass, Quality::DominantSeventh)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;

    /// A slice sounding the named notes, lowest first.
    fn slice(names: &[&str]) -> Slice {
        let note = |(i, name): (usize, &&str)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 40 + 5 * i as i32,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        let notes = names.iter().enumerate().map(note).collect();
        Slice {
            start: 0.0,
            duration: 1.0,
            notes,
            measure: 0,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    }

    #[test]
    fn a_six_four_proposes_the_dominant_on_its_bass() {
        let proposed = propose_cadential_dominant(&[slice(&["G", "C", "E", "G"])], 0, &[]);
        assert!(proposed.contains(&Chord::new(tpc_from_name("G").unwrap(), Quality::Major)));
    }

    #[test]
    fn a_minor_six_four_proposes_the_dominant_on_its_bass() {
        let proposed = propose_cadential_dominant(&[slice(&["G", "C", "Eb"])], 0, &[]);
        assert!(proposed.contains(&Chord::new(tpc_from_name("G").unwrap(), Quality::Major)));
    }

    #[test]
    fn a_root_position_triad_proposes_nothing() {
        assert!(propose_cadential_dominant(&[slice(&["C", "E", "G"])], 0, &[]).is_empty());
    }

    #[test]
    fn a_six_four_with_the_dominant_third_proposes_nothing() {
        assert!(propose_cadential_dominant(&[slice(&["G", "C", "E", "B"])], 0, &[]).is_empty());
    }
}
