//! A leading chord above a tonic pedal (decision 54 of docs/design/listener-state.md). A pedal point "begins as a chord tone,
//! then becomes an NCT as the harmonies around it change", and the chords above a tonic pedal are analysed, though the pedal
//! represents the tonic harmony all the while (Kostka, Payne and Almén 2023, p. 210). "The progression I–IV–V7–I is
//! particularly frequent over a tonic pedal", and vii°7 often takes the place of the V7 (Aldwell, Schachter and Cadwallader
//! 2019, pp. 407, 419). IV holds the tonic; V7 and the leading-tone chords do not, so no note of theirs is heard as the bass.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::evidence::notes::{NotesFound, chord_span, identifying_members_among, members_sounding};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::sounding;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// The semitones from the tonic up to the root of the dominant seventh and of the leading-tone chords.
const DOMINANT: u8 = 7;
const LEADING_TONE: u8 = 11;

/// Returns the notes by which the chord of a reading, which lasts from slice `start` to slice `end`, is heard at slice `now`
/// above a tonic pedal, if it is: the pedal at `now` as the bass, and before the chord began, and the notes above it that state
/// the chord. It is the dominant seventh or a leading-tone chord of the reading's key, the notes above the bass state it whole, at
/// once by `now` or in succession by `end`, and the bass has stayed on the tonic, held or struck again, since before the chord
/// began. It is not so heard where the notes at `now` state a chord together with the bass.
pub fn under(
    slices: &[Slice],
    (start, now, end): (usize, usize, usize),
    label: &Label,
) -> Option<NotesFound> {
    let bass = slices[now].bass().filter(|bass| above_tonic(label, bass.tpc) == 0)?;
    let stays = |at: usize| slices[at].bass().is_some_and(|other| other.midi == bass.midi);
    let stated = |at: usize| {
        let is_above = |note: &&SliceNote| pitch_class(note.tpc) != pitch_class(bass.tpc);
        let above: Vec<SliceNote> = slices[at].notes.iter().filter(is_above).copied().collect();
        let is_stated = sounding::state_a_whole_chord(&above) && sounding::state(&above, label.chord());
        is_stated.then(|| members_sounding(slices, (at, at), label.chord()))
    };
    let is_heard = is_leading_chord(label)
        && start > 0
        && (start - 1..=now).all(stays)
        && !sounding::state_a_whole_chord(&slices[now].notes);
    if !is_heard {
        return None;
    }
    let in_succession = || stated_in_succession(slices, (start, end), (label.chord(), bass.tpc));
    Some(NotesFound {
        bass: HeardNote::lowest(slices, now)?,
        members: (start..=now).find_map(stated).or_else(in_succession)?,
        also: HeardNotes::found(HeardNote::lowest(slices, start - 1).into_iter()),
    })
}

/// Whether a tonic pedal could sound at slice `now` under the chord that a reading names (`under`): the bass is the tonic of its
/// key, and the chord a leading one.
pub fn may_be_under(slices: &[Slice], now: usize, label: &Label) -> bool {
    is_leading_chord(label) && slices[now].bass().is_some_and(|bass| above_tonic(label, bass.tpc) == 0)
}

/// Whether `bass` is the tonic of a reading's key, or of the key its chord is applied to, and the chord a leading one there, which
/// lacks that tonic.
pub fn is_pedal_of(label: &Label, bass: Tpc) -> bool {
    let within = Label { key: label.tonicized.unwrap_or(label.key), tonicized: None, ..*label };
    is_leading_chord(&within) && above_tonic(&within, bass) == 0
}

/// Reports whether the chord of a reading that a history gives the moment, begun where that history's chord began, is heard
/// there above a tonic pedal.
pub fn is_under_reading(heard: &Heard, hypothesis: KeyHypothesisId, label: &Label) -> bool {
    let span = heard.segment_at(hypothesis, heard.now()).map(|s| chord_span(heard, (hypothesis, None), &s));
    span.is_some_and(|(start, end)| under(heard.slices(), (start, heard.now(), end), label).is_some())
}

/// Returns the notes above a bass on the pitch class of `pedal` that state a chord over the slices from its first to its last,
/// if they do, though they may never sound together: "some (or all) of the chord tones may appear in succession", and to find the
/// harmony one is to "imagine the notes as if they were played at the same time" (Burstein and Straus 2016, p. 125).
fn stated_in_succession(
    slices: &[Slice],
    over: (usize, usize),
    (chord, pedal): (Chord, Tpc),
) -> Option<HeardNotes> {
    let is_above = |note: &SliceNote| pitch_class(note.tpc) != pitch_class(pedal);
    identifying_members_among(slices, over, chord, is_above).ok()
}

/// Reports whether a reading names the dominant seventh or a leading-tone chord of its key.
fn is_leading_chord(label: &Label) -> bool {
    let root = above_tonic(label, label.root);
    match label.quality {
        Quality::DominantSeventh => root == DOMINANT,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            root == LEADING_TONE
        }
        _ => false,
    }
}

/// How many semitones a note lies above the tonic of a reading's key.
fn above_tonic(label: &Label, tpc: Tpc) -> u8 {
    (pitch_class(tpc) + 12 - pitch_class(label.key.tonic)) % 12
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::key::{Key, Mode};

    /// Returns slices a quarter note long, each with its notes, lowest first, as names and MIDI numbers.
    fn slices(specs: &[&[(&str, i32)]]) -> Vec<Slice> {
        let note = |&(name, midi): &(&str, i32)| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 0,
            melody: false,
        };
        let slice = |(at, notes): (usize, &&[(&str, i32)])| Slice {
            start: at as f64,
            duration: 1.0,
            notes: notes.iter().map(note).collect(),
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        specs.iter().enumerate().map(slice).collect()
    }

    /// Whether a chord that lasts from the second slice to the last is heard above a tonic pedal at the second, in A major.
    fn is_above_a(specs: &[&[(&str, i32)]], root: &str, quality: Quality) -> bool {
        let key = Key { tonic: tpc_from_name("A").unwrap(), mode: Mode::Major };
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let label = Label::new(key, None, chord, chord.root);
        under(&slices(specs), (1, 1, specs.len() - 1), &label).is_some()
    }

    const TONIC: &[(&str, i32)] = &[("A", 57), ("C#", 61), ("E", 64)];
    const LEADING: &[(&str, i32)] = &[("A", 57), ("D", 62), ("G#", 68), ("B", 71)];

    #[test]
    fn a_leading_tone_triad_is_heard_above_the_tonic_that_stays() {
        assert!(is_above_a(&[TONIC, LEADING], "G#", Quality::Diminished));
    }

    #[test]
    fn a_tonic_struck_with_the_chord_is_no_pedal() {
        let dominant: &[(&str, i32)] = &[("E", 52), ("G#", 68), ("B", 71)];
        assert!(!is_above_a(&[dominant, LEADING], "G#", Quality::Diminished));
    }

    #[test]
    fn a_chord_the_notes_do_not_state_whole_is_not_heard() {
        let thin: &[(&str, i32)] = &[("A", 57), ("D", 62), ("B", 71)];
        assert!(!is_above_a(&[TONIC, thin], "G#", Quality::Diminished));
    }

    #[test]
    fn a_dominant_seventh_whose_notes_come_in_succession_is_heard() {
        let third: &[(&str, i32)] = &[("A", 57), ("G#", 68), ("B", 71)];
        let root: &[(&str, i32)] = &[("A", 57), ("E", 64), ("G#", 68)];
        let seventh: &[(&str, i32)] = &[("A", 57), ("D", 62), ("G#", 68)];
        assert!(is_above_a(&[TONIC, third, root, seventh], "E", Quality::DominantSeventh));
        assert!(!is_above_a(&[TONIC, third, root], "E", Quality::DominantSeventh));
    }

    #[test]
    fn only_a_leading_chord_of_the_key_is_heard_so() {
        let supertonic: &[(&str, i32)] = &[("A", 57), ("B", 59), ("D", 62), ("F#", 66)];
        assert!(!is_above_a(&[TONIC, supertonic], "B", Quality::Minor));
    }
}
