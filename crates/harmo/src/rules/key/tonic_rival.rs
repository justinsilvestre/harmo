//! Keeps a triad's reading as the tonic of a key of its own
//! among the candidates for a chord opening there.

use crate::engine::key::hooks::{KeyHook, RivalCandidate};
use crate::engine::model::{Function, Reading};
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::key::{Key, Mode};

pub const RULES: &[Rule] = &[Rule {
    id: "key.tonic_rival",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Keep a major or minor triad heard as a degree of a key also as the tonic of its own key, \
              one of the closely related keys to which the music may turn, scored a little below its fit \
              where its fit alone would not have kept it among the candidates",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "pp. 300–301 (the closely related keys are those of the diatonic major and minor triads of the home key)",
    }],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[COST],
    hooks: &[Hook::Key(KeyHook::RivalCandidate(tonic_rival))],
}];

/// How far below its fit to the slice the rival scores where it is kept only as a rival.
const COST: Param = Param {
    index: 0,
    name: "cost",
    default: 1.0,
    unit: "score",
    provenance: "measured, r50 and r53 (against no rival, both experts' keys offered where they differ on tune: \
                 at 0 +1.00 but the Mozart sonatas' unexplained key alternatives +0.0011 beyond tolerance; \
                 0.5 +0.38 [-0.25,+1.17]; 0.75 +0.56; 1 +0.59 [+0.09,+1.30]; 1.5 +0.51; 2 +0.30 [0.00,+0.83])",
};
/// Returns the triad's reading as the tonic of its own key, for a triad heard as another degree.
fn tonic_rival(reading: &Reading, _: &Slice, params: &[f64]) -> Option<RivalCandidate> {
    let mode = match reading.chord.quality {
        Quality::Major => Mode::Major,
        Quality::Minor => Mode::Minor,
        _ => return None,
    };
    let own = Key::new(reading.chord.root, mode);
    if own == reading.function.key {
        return None;
    }
    let rival = Reading { chord: reading.chord, function: Function::diatonic(own) };
    Some(RivalCandidate { reading: rival, cost: COST.read(params) as f32 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;

    fn tpc(name: &str) -> i32 {
        tpc_from_name(name).unwrap()
    }

    fn reading(root: &str, quality: Quality, key: Key) -> Reading {
        Reading { chord: Chord::new(tpc(root), quality), function: Function::diatonic(key) }
    }

    fn empty_slice() -> Slice {
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    #[test]
    fn a_mediant_has_its_own_minor_key_as_its_rival() {
        let iii = reading("G#", Quality::Minor, Key::new(tpc("E"), Mode::Major));
        let rival = tonic_rival(&iii, &empty_slice(), &[1.0]);
        assert_eq!(rival.map(|r| r.reading.function.key), Some(Key::new(tpc("G#"), Mode::Minor)));
    }

    #[test]
    fn a_tonic_triad_has_no_rival() {
        let tonic = reading("E", Quality::Major, Key::new(tpc("E"), Mode::Major));
        assert!(tonic_rival(&tonic, &empty_slice(), &[1.0]).is_none());
    }

    #[test]
    fn a_seventh_chord_has_no_rival() {
        let seventh = reading("B", Quality::DominantSeventh, Key::new(tpc("E"), Mode::Major));
        assert!(tonic_rival(&seventh, &empty_slice(), &[1.0]).is_none());
    }

    #[test]
    fn the_rival_carries_the_rules_cost() {
        let vi = reading("C#", Quality::Minor, Key::new(tpc("E"), Mode::Major));
        assert_eq!(tonic_rival(&vi, &empty_slice(), &[1.0]).map(|r| r.cost), Some(1.0));
    }
}
