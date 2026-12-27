//! What a history told remembers as the reading's chord arrives, of which only what the notes bear out is told: a memory keeps
//! each cadence that its chords imply, and "harmonies alone do not determine where cadences occur" (Burstein and Straus
//! 2016, p. 114).

use crate::engine::model::KeySegment;
use crate::memory::key::{CadenceHeard, Completion, Confirmation, KeyMemory, is_tonic};
use crate::offers::evidence::notes::{classes_of, identifying_members_sound};
use crate::readers::cadence::CadenceKind;
use crate::readers::cadence::borne_out::borne_out;
use crate::readers::cadence::chords::cadential_dominant_key;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// What is remembered as a chord arrives, with the cadences that the notes bear out.
pub struct Past {
    pub memory: KeyMemory,
    /// What confirmed the key held: the first phrase to end on its tonic or dominant, else its authentic cadence on the
    /// strongest beat, else its first cadential six-four.
    pub confirmation: Option<Confirmation>,
    /// The last cadence heard, in whatever key.
    pub cadence: Option<CadenceHeard>,
    /// The first slice of the last chord closed.
    last_start: Option<usize>,
}

impl Past {
    /// What is remembered once the piece's first chord has closed, before the chord that begins on slice `next`.
    pub fn opening(first: &KeySegment, next: usize, slices: &[Slice]) -> Past {
        let past =
            Past { memory: KeyMemory::opening(first), confirmation: None, cadence: None, last_start: None };
        past.after(first, next, slices)
    }

    /// What is remembered once a chord has closed, before the one that begins on slice `next`.
    pub fn after(self, chord: &KeySegment, next: usize, slices: &[Slice]) -> Past {
        let key = chord.function.key;
        let is_held = key == self.memory.held.key;
        let entered = self.memory.entering(key, chord.heard.start);
        let memory = entered.after(chord, slices);
        let heard = memory.cadence.filter(|_| memory.cadence != entered.cadence);
        let cadence = heard.filter(|cadence| is_borne_out(cadence, (self.last_start, next), slices));
        let confirmed = self.confirmation.filter(|_| is_held);
        let by_chord = [cadence.map(confirmation_by), phrase_ending(chord, next, slices)];
        let confirmation =
            by_chord.into_iter().flatten().fold(confirmed, |known, new| Some(stronger(known, new)));
        Past {
            memory,
            confirmation,
            cadence: cadence.or(self.cadence),
            last_start: Some(chord.heard.start as usize),
        }
    }
}

fn confirmation_by(cadence: CadenceHeard) -> Confirmation {
    match cadence.completion {
        Completion::AuthenticCadence(arrival) => Confirmation::AuthenticCadence(arrival),
        Completion::CadentialSixFour(at) => Confirmation::CadentialSixFour(at),
    }
}

fn stronger(known: Option<Confirmation>, new: Confirmation) -> Confirmation {
    let strength = |confirmation: Confirmation| match confirmation {
        Confirmation::PhraseEnding(_) => (2, 0),
        Confirmation::AuthenticCadence(arrival) => (1, arrival.level),
        Confirmation::CadentialSixFour(_) => (0, 0),
    };
    known.filter(|&known| strength(known) >= strength(new)).unwrap_or(new)
}

/// Whether the notes state a cadence that the chord before slice `next` completes, after a chord begun at `before`.
fn is_borne_out(cadence: &CadenceHeard, (before, next): (Option<usize>, usize), slices: &[Slice]) -> bool {
    match cadence.completion {
        Completion::AuthenticCadence(arrival) => [CadenceKind::Pac, CadenceKind::Iac]
            .into_iter()
            .any(|kind| borne_out(slices, arrival.at as usize, (kind, cadence.key)).is_ok()),
        Completion::CadentialSixFour(at) => {
            before.is_some_and(|before| is_six_four_stated(cadence.key, (before, at as usize, next), slices))
        }
    }
}

/// Whether the tonic chord sounds from slice `six_four` over the fifth of the key, and the dominant from slice `dominant`
/// over the same bass.
fn is_six_four_stated(key: Key, (six_four, dominant, next): (usize, usize, usize), slices: &[Slice]) -> bool {
    let states = |chord, (from, until): (usize, usize)| {
        from < until && identifying_members_sound(chord, classes_of(slices, (from, until - 1)))
    };
    let is_on_dominant = |at: usize| slices[at].bass().is_some_and(|note| note.tpc == key.tonic + 1);
    let is_minor = key.mode == Mode::Minor;
    let tonic = Chord::new(key.tonic, if is_minor { Quality::Minor } else { Quality::Major });
    states(tonic, (six_four, dominant))
        && states(Chord::new(key.tonic + 1, Quality::Major), (dominant, next))
        && is_on_dominant(six_four)
        && is_on_dominant(dominant)
}

/// The end of the phrase that a fermata closes on the chord before slice `next`, where that chord is the tonic or the dominant
/// of its key in root position: a phrase that ends otherwise says nothing for the key.
fn phrase_ending(chord: &KeySegment, next: usize, slices: &[Slice]) -> Option<Confirmation> {
    let start = chord.heard.start as usize;
    let is_goal = is_tonic(chord) && chord.heard.bass_tpc() == chord.heard.chord.root
        || cadential_dominant_key(chord, slices).is_some();
    let end = (start..next)
        .find(|&at| slices.get(at + 1).is_some_and(|after| after.phrase != slices[at].phrase))?;
    is_goal.then_some(Confirmation::PhraseEnding(end as u32))
}
