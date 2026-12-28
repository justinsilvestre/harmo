//! Rules that read a six-four over the dominant also as the dominant it delays.

use crate::engine::chord::hooks::ChordHook;
use crate::engine::rule::{Citation, Hook, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::chord::proposal::SuggestedBy;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use std::sync::Arc;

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
    six_four(std::slice::from_ref(slice), 0)?.iter().next().map(HeardNote::tpc)
}

/// Returns the notes by which `six_four_bass` finds a six-four in slice `index`, the bass first.
fn six_four(slices: &[Slice], index: usize) -> Option<HeardNotes> {
    let slice = &slices[index];
    let lowest = HeardNote::lowest(slices, index)?;
    let bass = lowest.tpc();
    let fits = |tpc: Tpc| tpc == bass || tpc == bass + FOURTH || SIXTHS.iter().any(|&s| tpc == bass + s);
    let fourth = HeardNote::first(slices, [index], bass + FOURTH)?;
    let sixths = SIXTHS.iter().filter_map(|sixth| HeardNote::first(slices, [index], bass + sixth));
    let notes = || HeardNotes::found([lowest, fourth].into_iter().chain(sixths));
    slice.notes.iter().all(|note| fits(note.tpc)).then(notes)
}

fn propose_cadential_dominant(slices: &[Slice], index: usize, _: &[f64]) -> Vec<(Chord, SuggestedBy)> {
    let Some(notes) = six_four(slices, index) else { return vec![] };
    let bass = slices[index].bass().map_or(0, |bass| bass.tpc);
    let on_bass =
        |quality| (Chord::new(bass, quality), SuggestedBy { notes, moves: Arc::new([]), beside: None });
    [Quality::Major, Quality::DominantSeventh].map(on_bass).into()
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

    fn proposes_g_major(names: &[&str]) -> bool {
        let g_major = Chord::new(tpc_from_name("G").unwrap(), Quality::Major);
        propose_cadential_dominant(&[slice(names)], 0, &[]).iter().any(|(chord, _)| *chord == g_major)
    }

    #[test]
    fn a_six_four_proposes_the_dominant_on_its_bass() {
        assert!(proposes_g_major(&["G", "C", "E", "G"]));
    }

    #[test]
    fn a_minor_six_four_proposes_the_dominant_on_its_bass() {
        assert!(proposes_g_major(&["G", "C", "Eb"]));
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
