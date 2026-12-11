//! Rules that keep both readings of a cadential six-four,
//! as the tonic six-four and as the dominant it delays,
//! among the candidates for a chord opening there.

use crate::engine::key::hooks::{KeyHook, RivalCandidate};
use crate::engine::model::Reading;
use crate::engine::rule::{Hook, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::chord::cadential::bass::CADENTIAL_SIX_FOUR;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Mode;

pub const RULES: &[Rule] = &[Rule {
    id: "function.cadential_rival",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Function,
    summary: "Where a slice sounds only a six-four, keep the tonic six-four and the dominant on its \
              bass, in the same key, as rival candidates for a chord opening there, whichever of \
              the two fits the slice better. Either reading of a cadential six-four is a correct \
              label, so each is weighed in the search on its own merits.",
    citations: &[CADENTIAL_SIX_FOUR],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::RivalCandidate(cadential_rival))],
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

/// Returns the dominant on the bass for a tonic triad over a six-four in its key,
/// and the tonic triad for that dominant. The tonic triad's quality follows the key's mode.
fn cadential_rival(reading: &Reading, slice: &Slice, _: &[f64]) -> Option<RivalCandidate> {
    let bass = six_four_bass(slice)?;
    let key = reading.function.key;
    if reading.function.tonicized.is_some() || bass != key.tonic + 1 {
        return None;
    }
    let tonic_quality = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    let tonic = Chord::new(key.tonic, tonic_quality);
    let dominant = Chord::new(bass, Quality::Major);
    let rival = match reading.chord {
        chord if chord == tonic => dominant,
        chord if chord.root == bass && matches!(chord.quality, Quality::Major | Quality::DominantSeventh) => {
            tonic
        }
        _ => return None,
    };
    Some(RivalCandidate { reading: Reading { chord: rival, ..*reading }, cost: 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::Function;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::key::Key;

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
        }
    }

    fn in_c(root: &str, quality: Quality) -> Reading {
        let key = Key::parse("C", "major").unwrap();
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        Reading { chord, function: Function::diatonic(key) }
    }

    #[test]
    fn the_tonic_six_four_has_the_dominant_as_its_rival() {
        let rival = cadential_rival(&in_c("C", Quality::Major), &slice(&["G", "C", "E"]), &[]);
        assert_eq!(rival.map(|r| r.reading.chord), Some(in_c("G", Quality::Major).chord));
    }

    #[test]
    fn the_dominant_over_a_six_four_has_the_tonic_six_four_as_its_rival() {
        let rival = cadential_rival(&in_c("G", Quality::Major), &slice(&["G", "C", "E"]), &[]);
        assert_eq!(rival.map(|r| r.reading.chord), Some(in_c("C", Quality::Major).chord));
    }

    #[test]
    fn a_six_four_over_another_degree_has_no_rival() {
        assert!(cadential_rival(&in_c("F", Quality::Major), &slice(&["C", "F", "A"]), &[]).is_none());
    }
}
