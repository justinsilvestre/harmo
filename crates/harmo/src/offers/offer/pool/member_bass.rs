//! The bass heard under a nonchord tone in the bass, for the offering of pasts in the search that holds a listener
//! state: where the lowest note at the moment is no member of the chord a history's reading names, the bass
//! heard is the member of that chord last heard lowest since the chord began (docs/design/listener-state.md, "The
//! bass, and a pedal point"; decision 21).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::label::Label;

/// Returns the member of the chord of a history's reading (`hypothesis`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; otherwise `None`.
pub fn of(heard: &Heard, hypothesis: KeyHypothesisId, label: Label) -> Option<Tpc> {
    let start = heard.segment_at(hypothesis, heard.now())?.heard.start as usize;
    since(heard, label, start)
}

/// Returns what `of` returns for a reading whose chord began at slice `start`.
pub fn since(heard: &Heard, label: Label, start: usize) -> Option<Tpc> {
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    if member_of(slices[now].bass()?.tpc).is_some() {
        return None;
    }
    let mut basses = (start..=now).rev().filter_map(|i| slices[i].bass());
    basses.find_map(|note| member_of(note.tpc))
}

/// Returns the member of a reading's chord heard lowest in register among the notes that sound lowest from slice
/// `first` to slice `last`, the moment's beat: the real bass of an accompaniment figure over the chord. Kostka, Payne and Almén hear the other notes that the left hand plays in
/// such a figure as "inner voices that are simply filling in the chords. They are not part of the bass line, so we
/// would not consider these notes to be creating inversions at all" (2023, p. 115), and the real bass "will depend on
/// the context, taking into account such factors as metric placement, duration, and register" (p. 134); of these,
/// register is the one that a figure's lowest note keeps however it falls against the beat (decision 25).
pub fn lowest_in_span(heard: &Heard, label: Label, (first, last): (usize, usize)) -> Option<Tpc> {
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let basses = heard.slices()[first..=last].iter().filter_map(|slice| slice.bass());
    let lowest = basses.filter(|note| member_of(note.tpc).is_some()).min_by_key(|note| note.midi)?;
    member_of(lowest.tpc)
}

/// Semitones in an octave.
const OCTAVE: i32 = 12;

/// The shortest time, in quarter notes, for which a note above the beat's lowest stays in the bass to be its bass,
/// rather than a passing note of a run.
const SHORTEST_BASS: f64 = 0.5;

/// Returns the members of a reading's chord heard in the bass of the moment's beat, slices `first` to `last`, each
/// lower than every note heard in the bass before it in the beat: the bass struck first, and a lower bass after it.
/// In a bass arpeggiation the note struck first "is the primary bass note in the measure", and a note after it
/// serves "the dual purpose of providing the 3rd of the chord and of giving the bass some variety" (Kostka, Payne
/// and Almén 2023, p. 115), so a note heard above a bass already struck in the beat is no bass of it; a lower note
/// keeps the place register gives it (decision 25). A note an octave or more above the lowest of the beat is no bass
/// of it, as a melody note struck before the bass is, and so is a note above the lowest that stays in the bass for
/// less than an eighth note, the first note of a run. The trial of decision 25's alternative
/// (`Alternative::BassStruckFirst`) takes these in place of the member lowest in register (`lowest_in_span`).
pub fn struck_first_or_lower(heard: &Heard, label: Label, (first, last): (usize, usize)) -> Vec<Tpc> {
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let slices = heard.slices();
    let basses: Vec<(usize, i32, Tpc)> =
        (first..=last).filter_map(|at| slices[at].bass().map(|note| (at, note.midi, note.tpc))).collect();
    let Some(floor) = basses.iter().map(|&(_, midi, _)| midi).min() else { return Vec::new() };
    // How long the note in the bass at slice `at` stays the bass from there.
    let held = |at: usize, midi: i32| -> f64 {
        let stays =
            |slice: &&crate::score::slicing::Slice| slice.bass().is_some_and(|note| note.midi == midi);
        slices[at..].iter().take_while(stays).map(|slice| slice.duration).sum()
    };
    let mut lowest = i32::MAX;
    let mut members = Vec::new();
    for (at, midi, tpc) in basses {
        if midi < lowest {
            lowest = midi;
            let in_bass = midi == floor || (midi - floor < OCTAVE && held(at, midi) >= SHORTEST_BASS - 1e-6);
            members.extend(member_of(tpc).filter(|_| in_bass));
        }
    }
    members
}
