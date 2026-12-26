//! What the history told of an offered reading (`offers::told`) remembered as the reading's chord arrived: its key,
//! the dominant chord whose goal it awaited, and the last cadence it heard.

use crate::heard::Heard;
use crate::memory::key::{Awaited, CadenceHeard, Completion, Confirmation, KeyHeld};
use crate::offers::told::ToldHistory;
use crate::score::slicing::Slice;
use serde::Serialize;

/// The key held in memory as a segment's chord arrived (the memory kind `memory.key_held`),
/// the dominant chord whose goal was awaited then (the memory kind `memory.open_items`),
/// and the last cadence heard (the memory kind `memory.cadences_heard`).
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct RememberedOutput {
    pub key: String,
    /// When the key's area began, in quarter notes.
    pub since: f64,
    /// The key of the piece's first area.
    pub home: String,
    /// The key of the area before, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The keys that some interpretation had held as its main key ever since the piece began, as the chord arrived: several
    /// while the opening was open between them, one once it had settled. The key held may be none of them, where the history
    /// names its chords in a local key.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opening_keys: Vec<String>,
    /// What had confirmed the key by the time the chord arrived, if anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_by: Option<ConfirmationOutput>,
    /// The dominant chord, in its key or applied, whose goal was awaited as the chord arrived, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awaited: Option<AwaitedOutput>,
    /// The last cadence heard before the chord arrived, in any key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_cadence: Option<CadenceOutput>,
}

/// A cadence heard, in the key it was heard in.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct CadenceOutput {
    /// `authentic_cadence` or `cadential_six_four`.
    pub kind: &'static str,
    pub key: String,
    /// When its last chord arrived, in quarter notes: the tonic of an authentic cadence,
    /// or the dominant that resolved a cadential six-four.
    pub at: f64,
}

/// A dominant chord heard and the goal it points to, as the hypothesis heard it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct AwaitedOutput {
    /// When the dominant began, in quarter notes: the first of a run of dominants on its root.
    pub at: f64,
    /// The dominant's Roman numeral as heard there, such as `V2/IV`.
    pub figure: String,
    /// The key the dominant was heard in.
    pub key: String,
    /// The key the dominant points to, whose tonic chord is its goal.
    pub goal: String,
    /// Whether the dominant was heard as applied to another degree.
    pub applied: bool,
}

/// What confirmed a key: a phrase ending since its area began, an authentic cadence or a cadential six-four.
/// A phrase ends where a fermata ends.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct ConfirmationOutput {
    /// `phrase_ending`, `authentic_cadence` or `cadential_six_four`.
    pub kind: &'static str,
    /// When it was heard, in quarter notes: where the last slice of the phrase that ended begins,
    /// where the tonic of an authentic cadence arrived, or where the dominant that resolved a cadential
    /// six-four arrived.
    pub at: f64,
}

/// Describes what the history told of a reading remembered as its chord arrived, as the memory reads it; none where that
/// chord is the history's first.
pub fn remembered_output(heard: &Heard, history: &ToldHistory) -> Option<RememberedOutput> {
    let memory = history.remembered(heard)?;
    let held = memory.held;
    let slices = heard.slices();
    let confirmation = held.confirmation(slices, &slices[history.chord_start()]);
    let opening = heard.shared_pools().keys_since_opening(heard).before(history.chord_start());
    let began = |at: u32| slices[history.told_start_of(heard, at as usize)].start;
    Some(RememberedOutput {
        key: held.key.name(),
        since: slices[held.start as usize].start,
        home: held.home.name(),
        before: held.before.map(|key| key.name()),
        opening_keys: opening.map(|key| key.name()).collect(),
        confirmed_by: confirmation.map(|confirmation| match confirmation {
            Confirmation::PhraseEnding => {
                ConfirmationOutput { kind: "phrase_ending", at: phrase_end(&held, slices) }
            }
            Confirmation::AuthenticCadence(at) => {
                ConfirmationOutput { kind: "authentic_cadence", at: began(at) }
            }
            Confirmation::CadentialSixFour(at) => {
                ConfirmationOutput { kind: "cadential_six_four", at: began(at) }
            }
        }),
        awaited: memory.open.goal.and_then(|awaited| awaited_output(history, awaited, began)),
        last_cadence: memory.cadence.map(|cadence| cadence_output(cadence, began)),
    })
}

/// Describes a cadence, given when the chord that begins on a slice is told to begin.
fn cadence_output(cadence: CadenceHeard, began: impl Fn(u32) -> f64) -> CadenceOutput {
    let (kind, at) = match cadence.completion {
        Completion::AuthenticCadence(arrival) => ("authentic_cadence", arrival.at),
        Completion::CadentialSixFour(at) => ("cadential_six_four", at),
    };
    CadenceOutput { kind, key: cadence.key.name(), at: began(at) }
}

/// Describes the dominant awaited, given when the chord that begins on a slice is told to begin.
fn awaited_output(
    history: &ToldHistory,
    awaited: Awaited,
    began: impl Fn(u32) -> f64,
) -> Option<AwaitedOutput> {
    let label = history.label_at(awaited.at as usize)?;
    Some(AwaitedOutput {
        at: began(awaited.at),
        figure: label.figure(),
        key: awaited.heard_in.name(),
        goal: awaited.key.name(),
        applied: awaited.applied,
    })
}

/// Returns where the last slice of the first phrase to end within a key area begins.
/// A phrase ended within the area.
fn phrase_end(held: &KeyHeld, slices: &[Slice]) -> f64 {
    let start = held.start as usize;
    let phrase = slices[start].phrase;
    let next =
        start + slices[start..].iter().position(|slice| slice.phrase != phrase).expect("a phrase ended");
    slices[next - 1].start
}
