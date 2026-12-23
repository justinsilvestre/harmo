//! Cuts a score into "salami slices": maximal spans during which no note starts or stops.

use super::meter::{first_position, levels_between, metric_level};
use super::model::{KeySignature, Measure, Note, Offset, Score};
use crate::pitch::Tpc;
use serde::Serialize;

const EPSILON: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct SliceNote {
    pub tpc: Tpc,
    pub midi: i32,
    /// True when the note starts at the beginning of the slice.
    pub attacked: bool,
    /// The metric level at the note's onset, which may precede the slice.
    pub onset_level: u8,
    /// The index of the note's part in score order, counted from the top of the score.
    pub part: u16,
    /// The note's voice within its part, as MusicXML numbers it (see `Note::voice`).
    /// A part and a voice together make one line.
    pub voice: u16,
    /// True when the note belongs to the score's melody voice (see `Score::melody_voice`).
    pub melody: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Slice {
    pub start: Offset,
    pub duration: Offset,
    /// Sounding notes, lowest first.
    pub notes: Vec<SliceNote>,
    pub measure: usize,
    pub metric_level: u8,
    /// The metric levels of the beats and parts of beats, level 1 and above, over which the slice is held: those that
    /// fall inside it, after its start, in order. No slice starts there, since no note starts or stops.
    pub crossed: Vec<u8>,
    /// The number of fermatas that end at or before the slice's start,
    /// which numbers the phrases of music that marks its phrase endings with fermatas,
    /// such as chorales.
    pub phrase: usize,
    /// The key signature in force at the slice's start.
    pub key_signature: Option<KeySignature>,
    /// For the first slice of a second or later ending, the first slice of the repeat's first ending.
    /// The music heard just before this slice is the music before that one, which the repeat plays again.
    pub replaces_ending: Option<usize>,
}

impl Slice {
    pub fn bass(&self) -> Option<&SliceNote> {
        self.notes.first()
    }

    /// Whether the slice is held over a position of the metric level or above, which falls inside it.
    pub fn is_held_over(&self, level: u8) -> bool {
        self.crossed.iter().any(|&crossed| crossed >= level)
    }

    /// Returns whether every sounding note has the same spelled pitch class,
    /// as in a single line or a passage in unison or octaves.
    pub fn is_single_line(&self) -> bool {
        self.notes.first().is_some_and(|first| self.notes.iter().all(|n| n.tpc == first.tpc))
    }
}

/// Slices the score at every note onset, note release and barline.
pub fn slice_score(score: &Score) -> Vec<Slice> {
    let times = breakpoints(score);
    let level_at = |time: Offset| level_at(&score.measures, time);
    let mut order: Vec<usize> = (0..score.notes.len()).collect();
    order.sort_by(|&a, &b| score.notes[a].onset.total_cmp(&score.notes[b].onset));
    let mut next = 0;
    let mut active: Vec<usize> = Vec::new();
    let mut slices = Vec::with_capacity(times.len());
    let notes = annotate_notes(score, &level_at);
    for window in times.windows(2) {
        let (start, end) = (window[0], window[1]);
        while next < order.len() && score.notes[order[next]].onset < end - EPSILON {
            active.push(order[next]);
            next += 1;
        }
        active.retain(|&i| score.notes[i].onset + score.notes[i].duration > start + EPSILON);
        let slice = make_slice(score, &notes, &active, window);
        slices.push(Slice {
            metric_level: level_at(start),
            crossed: crossed(&score.measures, window),
            ..slice
        });
    }
    mark_later_endings(&mut slices, score);
    slices
}

fn breakpoints(score: &Score) -> Vec<Offset> {
    let note_times = score.notes.iter().flat_map(|n| [n.onset, n.onset + n.duration]);
    let barlines = score.measures.iter().map(|m| m.start).chain([score.end()]);
    let mut times: Vec<Offset> = note_times.chain(barlines).filter(|&t| t <= score.end() + EPSILON).collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < EPSILON);
    times
}

/// Returns each note as it sounds in the slice it starts, with `attacked` false for tied notes.
fn annotate_notes(score: &Score, level_at: &impl Fn(Offset) -> u8) -> Vec<SliceNote> {
    let melody_voice = score.melody_voice();
    let annotate = |n: &Note| SliceNote {
        tpc: n.tpc,
        midi: n.midi,
        attacked: !n.tied_from_previous,
        onset_level: level_at(n.onset),
        part: n.part,
        voice: n.voice,
        melody: n.part == 0 && Some(n.voice) == melody_voice,
    };
    score.notes.iter().map(annotate).collect()
}

/// Returns the slice of `window` sounding the active notes, its metric level left at 0 and the beats it is held over left
/// out for the caller to set.
fn make_slice(score: &Score, annotated: &[SliceNote], active: &[usize], window: &[Offset]) -> Slice {
    let (start, end) = (window[0], window[1]);
    let starts_here = |i: usize| (score.notes[i].onset - start).abs() < EPSILON;
    let mut notes: Vec<SliceNote> = active
        .iter()
        .map(|&i| SliceNote { attacked: annotated[i].attacked && starts_here(i), ..annotated[i] })
        .collect();
    notes.sort_by_key(|n| n.midi);
    let measure = measure_at(&score.measures, start);
    let phrase = score.fermata_ends.partition_point(|&t| t <= start + EPSILON);
    let signatures_begun = score.key_signatures.partition_point(|k| k.start <= start + EPSILON);
    let key_signature = signatures_begun.checked_sub(1).map(|i| score.key_signatures[i]);
    let replaces_ending = None;
    Slice {
        start,
        duration: end - start,
        notes,
        measure,
        metric_level: 0,
        crossed: vec![],
        phrase,
        key_signature,
        replaces_ending,
    }
}

/// Marks the first slice of each later ending with the first slice of its first ending.
fn mark_later_endings(slices: &mut [Slice], score: &Score) {
    let slice_at = |time: Offset| slices.partition_point(|s| s.start < time - EPSILON);
    let marks: Vec<(usize, usize)> = score
        .later_endings
        .iter()
        .map(|ending| (slice_at(ending.start), slice_at(ending.first_start)))
        .filter(|&(at, first)| first < at && at < slices.len())
        .collect();
    for (at, first) in marks {
        slices[at].replaces_ending = Some(first);
    }
}

/// The metric levels of the beats and parts of beats inside `window`, which no barline crosses.
fn crossed(measures: &[Measure], window: &[Offset]) -> Vec<u8> {
    let index = measure_at(measures, window[0]);
    let Some(measure) = measures.get(index) else { return vec![] };
    let begins = measure.start - first_position(measures, index);
    levels_between(measure, window[0] - begins, window[1] - begins)
}

fn level_at(measures: &[Measure], time: Offset) -> u8 {
    let index = measure_at(measures, time);
    measures.get(index).map_or(0, |m| metric_level(m, time - m.start + first_position(measures, index)))
}

/// Returns the index of the measure containing a time.
pub fn measure_at(measures: &[Measure], time: Offset) -> usize {
    measures.partition_point(|m| m.start <= time + EPSILON).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::model::{LaterEnding, Measure};

    fn slice_of(names: &[&str]) -> Slice {
        let note = |name: &&str| SliceNote {
            tpc: crate::pitch::tpc_from_name(name).unwrap(),
            midi: 60,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        let notes = names.iter().map(note).collect();
        Slice {
            start: 0.0,
            duration: 1.0,
            notes,
            measure: 0,
            metric_level: 0,
            crossed: vec![],
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    #[test]
    fn notes_of_one_spelling_in_octaves_are_a_single_line() {
        assert!(slice_of(&["C", "C"]).is_single_line());
    }

    #[test]
    fn enharmonic_notes_are_not_a_single_line() {
        assert!(!slice_of(&["C#", "Db"]).is_single_line());
    }

    #[test]
    fn a_rest_is_not_a_single_line() {
        assert!(!slice_of(&[]).is_single_line());
    }

    fn note(onset: f64, duration: f64, midi: i32) -> Note {
        Note {
            onset,
            duration,
            tpc: 0,
            midi,
            part: 0,
            voice: 1,
            tied_from_previous: false,
            has_fermata: false,
        }
    }

    fn score(notes: Vec<Note>) -> Score {
        let measure = Measure { number: "1".into(), start: 0.0, duration: 4.0, beats: 4, beat_type: 4 };
        Score { notes, measures: vec![measure], ..Score::default() }
    }

    #[test]
    fn overlapping_notes_produce_three_slices() {
        let slices = slice_score(&score(vec![note(0.0, 2.0, 60), note(1.0, 3.0, 64)]));
        assert_eq!(slices.len(), 3);
    }

    #[test]
    fn a_slice_records_the_beats_it_is_held_over() {
        let slices = slice_score(&score(vec![note(0.0, 2.5, 60), note(2.5, 1.5, 64)]));
        assert_eq!([&slices[0].crossed[..], &slices[1].crossed[..]], [&[1, 2, 1, 3][..], &[2, 1][..]]);
        assert!(slices[0].is_held_over(3) && !slices[1].is_held_over(3));
    }

    #[test]
    fn held_notes_are_not_reattacked() {
        let slices = slice_score(&score(vec![note(0.0, 4.0, 60), note(2.0, 2.0, 64)]));
        assert!(!slices[1].notes[0].attacked);
    }

    #[test]
    fn held_notes_keep_their_onset_level() {
        let slices = slice_score(&score(vec![note(1.0, 3.0, 60), note(2.0, 2.0, 64)]));
        assert_eq!(slices[1].notes[0].onset_level, 2);
    }

    #[test]
    fn slices_after_a_fermata_begin_a_new_phrase() {
        let score = Score { fermata_ends: vec![2.0], ..score(vec![note(0.0, 2.0, 60), note(2.0, 2.0, 62)]) };
        assert_eq!(slice_score(&score)[1].phrase, 1);
    }

    #[test]
    fn the_first_slice_of_a_second_ending_names_the_first_slice_of_its_first_ending() {
        let notes = (0..3).map(|bar| note(4.0 * bar as f64, 4.0, 60)).collect();
        let measure = |bar: usize| Measure {
            number: bar.to_string(),
            start: 4.0 * bar as f64,
            duration: 4.0,
            beats: 4,
            beat_type: 4,
        };
        let later = LaterEnding { first_start: 4.0, start: 8.0 };
        let score =
            Score { measures: (0..3).map(measure).collect(), later_endings: vec![later], ..score(notes) };
        assert_eq!(slice_score(&score)[2].replaces_ending, Some(1));
    }

    #[test]
    fn slices_carry_the_key_signature_in_force() {
        let signature = KeySignature { start: 2.0, fifths: 1 };
        let score =
            Score { key_signatures: vec![signature], ..score(vec![note(0.0, 2.0, 60), note(2.0, 2.0, 62)]) };
        assert_eq!(slice_score(&score)[1].key_signature, Some(signature));
    }

    #[test]
    fn slices_before_the_first_key_signature_have_none() {
        let signature = KeySignature { start: 2.0, fifths: 1 };
        let score =
            Score { key_signatures: vec![signature], ..score(vec![note(0.0, 2.0, 60), note(2.0, 2.0, 62)]) };
        assert_eq!(slice_score(&score)[0].key_signature, None);
    }

    #[test]
    fn slice_notes_are_ordered_from_the_bass() {
        let slices = slice_score(&score(vec![note(0.0, 4.0, 67), note(0.0, 4.0, 48)]));
        assert_eq!(slices[0].bass().map(|n| n.midi), Some(48));
    }
}
