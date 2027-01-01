//! The roots that the chords offered at a slice may have, whatever comes after it. Every reading offered at a slice comes from an
//! interpretation that the search stored there: it has that one's chord, a triad that the chord goes on as once it lets go of its
//! seventh or root (`rules::chord::let_go`), or the other spelling of a dominant whose root is silent (`added::rootless`). So where no
//! interpretation stored has a chord on a root, none is offered there, and the readings needn't be ranked to tell.

use super::{KEYS, key_index};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::let_go::upper_triad;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use crate::theory::label::Label;

/// The roots of the chords that may be offered at one slice, each a set of pitch classes as bits.
#[derive(Clone, Copy, Debug, Default)]
pub struct RootsHeld {
    any: u16,
    /// Those of the chords to which a dominant may go (`is_goal`).
    of_goals: u16,
    /// The tonics whose dominants may be offered.
    of_dominants: u16,
    /// By key, the degrees to which a dominant offered there may be applied.
    applied_to: [u16; KEYS],
}

impl RootsHeld {
    /// Finds them at every slice of the analysis that `heard` hears.
    pub fn at_each_slice(heard: &Heard) -> Vec<RootsHeld> {
        let heard = heard.to_the_end();
        let mut first = 0;
        let at_slice = |at: usize| {
            let stored = first..heard.first_stored_after(at);
            first = stored.end;
            let held =
                stored.map(KeyHypothesisId::new).filter_map(|id| Some((id, heard.reading_at(id, at)?)));
            RootsHeld::of(held.flat_map(|(id, label)| in_key_held(&heard, id, label).chain([label])))
        };
        let mut roots: Vec<RootsHeld> = (0..heard.slices().len()).map(at_slice).collect();
        // While a chord goes on, a reading may name it as it is named later (`pool::futures`).
        for at in (1..roots.len()).rev() {
            let later = roots[at].applied_to;
            roots[at - 1].name_as(later);
        }
        roots
    }

    /// Finds them from the readings that the interpretations stored at a slice hold.
    pub fn of(held: impl Iterator<Item = Label>) -> RootsHeld {
        let mut roots = RootsHeld::default();
        for label in held {
            for chord in offered_from(label.chord()) {
                roots.add(chord);
                let tonics = tonics_of(chord);
                roots.of_dominants |= tonics;
                if let Some(degree) = label.tonicized {
                    roots.applied_to[index(label.key)] |= tonics & bit(degree.tonic);
                }
            }
        }
        roots
    }

    /// Lets the dominants among the chords be applied as those of the next slice may be.
    fn name_as(&mut self, later: [u16; KEYS]) {
        for (own, later) in self.applied_to.iter_mut().zip(later) {
            *own |= later & self.of_dominants;
        }
    }

    fn add(&mut self, chord: Chord) {
        // A diminished seventh chord may be spelled on each of its notes.
        let count = if chord.quality == Quality::DiminishedSeventh { 4 } else { 1 };
        let roots = chord.members().take(count).fold(0, |set, root| set | bit(root));
        self.any |= roots;
        if is_goal(chord.quality) {
            self.of_goals |= roots;
        }
    }

    /// Whether a chord on the root may be offered.
    pub fn may_have(self, root: Tpc) -> bool {
        self.any & bit(root) != 0
    }

    /// Whether a chord on the root to which a dominant may go may be offered.
    pub fn may_have_goal(self, root: Tpc) -> bool {
        self.of_goals & bit(root) != 0
    }

    /// Whether a dominant applied to the degree of the key may be offered.
    pub fn may_have_applied_to(self, degree: Key, key: Key) -> bool {
        self.applied_to[index(key)] & bit(degree.tonic) != 0
    }

    /// Whether the chord may be offered.
    pub fn may_offer(self, chord: Chord) -> bool {
        if is_goal(chord.quality) { self.may_have_goal(chord.root) } else { self.may_have(chord.root) }
    }
}

/// Whether a chord of the quality may be one that a chord named by its resolution goes to (`by_resolution`).
pub fn is_goal(quality: Quality) -> bool {
    matches!(quality, Quality::Major | Quality::Minor | Quality::DominantSeventh)
}

/// The chord of a reading named in the key that the interpretation holds, as applied to each local tonic that it holds possible: V/V in C
/// beside V in G (`by_states::answers`).
fn in_key_held(heard: &Heard, id: KeyHypothesisId, label: Label) -> impl Iterator<Item = Label> {
    let play = heard.keys_in_play(id).map(|now| now.play);
    play.into_iter().flat_map(move |play| {
        let applied = move |local| Label::new(play.established, Some(local), label.chord(), label.bass());
        play.locals.keys().map(applied)
    })
}

fn index(key: Key) -> usize {
    key_index(pitch_class(key.tonic), key.mode)
}

/// The tonics whose dominant the chord is, in any spelling, as a set of pitch classes.
fn tonics_of(chord: Chord) -> u16 {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => bit(chord.root - 1),
        Quality::Diminished | Quality::HalfDiminishedSeventh => bit(chord.root - 5),
        Quality::DiminishedSeventh => chord.members().fold(0, |set, root| set | bit(root - 5)),
        _ => 0,
    }
}

/// The chords of the readings that may be offered from an interpretation that holds the chord.
fn offered_from(chord: Chord) -> impl Iterator<Item = Chord> {
    let triad = chord.quality.triad().map(|quality| Chord::new(chord.root, quality));
    let own = [Some(chord), triad, upper_triad(chord)].into_iter().flatten();
    own.flat_map(|chord| [Some(chord), other_spelling(chord)]).flatten()
}

/// The dominant seventh without its root, or the leading-tone triad with one.
fn other_spelling(chord: Chord) -> Option<Chord> {
    match chord.quality {
        Quality::DominantSeventh => Some(Chord::new(chord.root + 4, Quality::Diminished)),
        Quality::Diminished => Some(Chord::new(chord.root - 4, Quality::DominantSeventh)),
        _ => None,
    }
}

fn bit(root: Tpc) -> u16 {
    1 << pitch_class(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::reading;
    use crate::pitch::tpc_from_name;
    use crate::theory::key::Mode;

    fn note(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note")
    }

    fn held(root: &str, quality: Quality) -> RootsHeld {
        RootsHeld::of([reading(("C", Mode::Major), None, (root, quality))].into_iter())
    }

    #[test]
    fn a_dominant_may_be_applied_to_the_degree_to_which_it_is_held_to_be() {
        let key = |tonic| Key::new(note(tonic), Mode::Major);
        let applied = reading(("C", Mode::Major), Some(("F", Mode::Major)), ("C", Quality::DominantSeventh));
        let roots = RootsHeld::of([applied].into_iter());
        assert!(roots.may_have_applied_to(key("F"), key("C")));
        assert!(!roots.may_have_applied_to(key("G"), key("C")));
        assert!(!roots.may_have_applied_to(key("F"), key("Bb")));
    }

    #[test]
    fn a_dominant_may_be_applied_as_it_is_at_the_next_slice() {
        let key = |tonic| Key::new(note(tonic), Mode::Major);
        let applied = reading(("C", Mode::Major), Some(("F", Mode::Major)), ("C", Quality::DominantSeventh));
        let later = RootsHeld::of([applied].into_iter()).applied_to;
        let mut same_root = held("C", Quality::Major);
        let mut other_root = held("G", Quality::Major);
        same_root.name_as(later);
        other_root.name_as(later);
        assert!(same_root.may_have_applied_to(key("F"), key("C")));
        assert!(!other_root.may_have_applied_to(key("F"), key("C")));
    }

    #[test]
    fn a_seventh_chord_may_go_on_as_the_triad_above_its_root() {
        assert!(held("D", Quality::MinorSeventh).may_offer(Chord::new(note("F"), Quality::Major)));
    }

    #[test]
    fn a_leading_tone_triad_may_be_spelled_as_a_dominant_seventh() {
        assert!(held("B", Quality::Diminished).may_offer(Chord::new(note("G"), Quality::DominantSeventh)));
    }

    #[test]
    fn a_root_that_no_chord_held_has_is_not_offered() {
        assert!(!held("C", Quality::Major).may_have(note("E")));
    }
}
