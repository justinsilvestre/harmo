//! Classes a note outside a chord by how its own line approaches and leaves it, as the sources class
//! nonchord tones (Kostka, Payne and Almén 2023, p. 186; Burstein and Straus 2016, p. 128).
//!
//! A note is a nonchord tone of a kind wherever any source's definition fits it. The sources' tendencies
//! (that a kind is usually accented or unaccented, short, diatonic, or resolves to a chord tone) are not part
//! of the definitions. The melodic part of the judgement names no chord, so it is formed once per note and
//! slice (`NoteLine::of`); only whether the note is held into the chord and whether it began as a chord
//! tone, which a pedal point asks, depend on the chord.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::letter_index;
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::lines::{Adjacent, next_in_line, onset_index, previous_across_rest, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};

/// The kinds of nonchord tone the sources define.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NonchordKind {
    /// Approached by step and left by step in the same direction (Kostka, Payne and Almén 2023, pp. 186–187).
    PassingTone,
    /// Approached by step and left by step in the opposite direction (p. 186, p. 195).
    NeighboringTone,
    /// Approached by the same tone, held or struck again, and left by step down (pp. 186, 195).
    Suspension,
    /// A suspension whose resolution a step down comes after other tones (p. 197).
    EmbellishedSuspension,
    /// Approached by the same tone and left by step up (pp. 186, 198).
    Retardation,
    /// Approached by leap and left by step, in either direction (pp. 186, 205–206).
    Appoggiatura,
    /// Approached by step and left by leap in the opposite direction (pp. 186, 207).
    EscapeTone,
    /// Approached by step and left by leap in the same direction, which Burstein and Straus count as an
    /// incomplete neighbor tone (2016, p. 133; glossary, p. 554).
    IncompleteNeighbor,
    /// An escape tone followed by an appoggiatura, the two round one tone (Kostka, Payne and Almén 2023, p. 207).
    NeighborGroup,
    /// Approached by step or leap and left by the same tone (pp. 186, 208–209).
    Anticipation,
    /// Held or struck again from a tone that began as a chord tone, while the harmony changes, in any voice
    /// (p. 210; with rests, p. 211).
    PedalPoint,
}

impl NonchordKind {
    /// Returns the kind's name as findings record it, such as `passing_tone`.
    pub fn name(self) -> &'static str {
        match self {
            NonchordKind::PassingTone => "passing_tone",
            NonchordKind::NeighboringTone => "neighboring_tone",
            NonchordKind::Suspension => "suspension",
            NonchordKind::EmbellishedSuspension => "embellished_suspension",
            NonchordKind::Retardation => "retardation",
            NonchordKind::Appoggiatura => "appoggiatura",
            NonchordKind::EscapeTone => "escape_tone",
            NonchordKind::IncompleteNeighbor => "incomplete_neighbor",
            NonchordKind::NeighborGroup => "neighbor_group",
            NonchordKind::Anticipation => "anticipation",
            NonchordKind::PedalPoint => "pedal_point",
        }
    }
}

/// Returns the kind of nonchord tone a sounding note makes against the context's chord, if any.
/// A note sounding on into the slice that opens the segment is held into the chord. The pedal point's
/// first chord is known only where the segment hears the note as its held bass, which it does from its
/// second slice on, so only a bass held so can be a pedal point.
pub fn nonchord_kind(context: &ChordSliceContext, line: &NoteLine) -> Option<NonchordKind> {
    let held_into_chord = context.is_opening && line.held;
    let pitch_class = line.note.midi.rem_euclid(12);
    let began_as_chord_tone = context
        .held_bass
        .is_some_and(|held| held.began_as_chord_tone && held.midi.rem_euclid(12) == pitch_class);
    line.kind(held_into_chord, began_as_chord_tone)
}

/// How a line moves into or out of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Motion {
    /// The same pitch, struck again.
    Same,
    /// A second, up (1) or down (-1): one or two semitones, or an augmented second.
    Step(i8),
    /// A larger interval, up (1) or down (-1).
    Leap(i8),
    /// The line is silent there.
    Silence,
    /// The note goes on past the look-ahead, so how it is left is not yet known.
    Beyond,
}

/// The most notes after a note that its line is followed for, within the look-ahead.
const MAX_FOLLOWING: usize = 8;

/// A sounding note's place in its own line, as heard at one slice.
#[derive(Clone, Debug)]
pub struct NoteLine {
    note: SliceNote,
    /// Whether the note has sounded since an earlier slice.
    pub held: bool,
    /// Whether the line sounded the note's pitch class just before it, in any octave and across a short rest.
    continues_pitch_class: bool,
    previous: Option<SliceNote>,
    /// The slice where `previous` is struck.
    previous_at: Option<usize>,
    before_previous: Option<SliceNote>,
    /// The notes of the line after this one, in order, as far as the look-ahead reaches.
    following: Vec<SliceNote>,
    /// Where the first of `following` is struck: its slice and its place among the slice's notes.
    pub next_at: Option<(usize, usize)>,
    /// Where the second of `following` is struck.
    pub after_next_at: Option<(usize, usize)>,
    /// Where each of `following` is struck.
    positions: Vec<(usize, usize)>,
    /// What ends `following`: silence, or the look-ahead.
    end: Motion,
    /// Whether the line is the note's implied voice (`in_implied_voice`).
    implied_voice: bool,
}

impl NoteLine {
    /// Returns the line of note `note` of slice `index`, looking no further than `LOOK_AHEAD` past the slice's start.
    pub fn of(slices: &[Slice], index: usize, note: &SliceNote) -> NoteLine {
        NoteLine::heard_until(slices, index, note, slices[index].start + LOOK_AHEAD)
    }

    /// Returns the line of note `note` of slice `index`, as heard by a later moment: following it no further
    /// than `until`.
    pub fn heard_until(slices: &[Slice], index: usize, note: &SliceNote, until: f64) -> NoteLine {
        let previous = adjacent_note(slices, previous_in_line(slices, index, note));
        let before_previous =
            previous.and_then(|(at, p)| adjacent_note(slices, previous_in_line(slices, at, &p)));
        let (positions, end) = following(slices, index, note, until);
        let following = positions.iter().map(|&(slice, index)| slices[slice].notes[index]).collect();
        NoteLine {
            note: *note,
            held: !note.attacked,
            continues_pitch_class: continues_pitch_class(slices, index, note),
            previous: previous.map(|(_, p)| p),
            previous_at: previous.map(|(at, _)| at),
            before_previous: before_previous.map(|(_, p)| p),
            following,
            next_at: positions.first().copied(),
            after_next_at: positions.get(1).copied(),
            positions,
            end,
            implied_voice: false,
        }
    }

    /// Returns the line as the search hears it, as `heard_until` does, but with a
    /// pedal point heard to go on across a rest of any length in the line (`pedal_onset`).
    pub fn heard_by_listener(slices: &[Slice], index: usize, note: &SliceNote, until: f64) -> NoteLine {
        let continues = previous_of_pitch_class(slices, index, note, f64::INFINITY).is_some();
        NoteLine { continues_pitch_class: continues, ..NoteLine::heard_until(slices, index, note, until) }
    }

    /// Returns the line with the note held through the notes of its line that strike it again at its own pitch, one
    /// after another, within the look-ahead: the suspended tone "can be struck again rather than held over", and the
    /// tone an anticipation anticipates is often "restruck" (Aldwell, Schachter and Cadwallader 2019, pp. 43–44), so a
    /// tone struck again is still the tone it was. The note keeps its own onset, and so its accent; how the line
    /// leaves it is its first move to another pitch.
    pub fn held_on(mut self) -> NoteLine {
        let repeats = self.following.iter().take_while(|next| next.midi == self.note.midi).count();
        self.following.drain(..repeats);
        self.positions.drain(..repeats);
        self.next_at = self.positions.first().copied();
        self.after_next_at = self.positions.get(1).copied();
        self
    }

    /// Returns the note's own implied voice, where its line leaps to it and away from it as a compound melody does,
    /// "leaping back and forth from one implied voice to the next" (Caplin 2024, p. 26, note 86): in a polyphonic
    /// melody "we hear important connections not just from one tone to the next but also among tones that are not
    /// immediately consecutive" (Aldwell, Schachter and Cadwallader 2019, p. 367), and the "delayed resolution of
    /// dissonances" belongs to one implied voice (Davis 2011, [5]). The voice comes to the note by step from the note
    /// before the one the line leaps from, or leaves it by step for the note after the one the line leaps to, the
    /// note of the other voice between being struck where no other line strikes, as a line moving on its own:
    /// notes that start together group together (Huron 2016, pp. 168–169), so a voice of a chord that leaps with the
    /// others implies no voice of its own. On a side where no note so lies a step from it, the line is as it sounds.
    /// Only the notes the line has struck within the look-ahead are read.
    pub fn in_implied_voice(&self, slices: &[Slice]) -> Option<NoteLine> {
        let (Motion::Leap(_), Motion::Leap(_)) = (self.approach(), self.departure()) else {
            return None;
        };
        let (part, voice) = (self.note.part, self.note.voice);
        let alone = |slice: usize| {
            slices[slice].notes.iter().all(|n| !n.attacked || (n.part, n.voice) == (part, voice))
        };
        let is_step = |motion: Motion| matches!(motion, Motion::Step(_));
        let from = self
            .before_previous
            .filter(|before| is_step(motion(before, &self.note)) && self.previous_at.is_some_and(alone));
        let to = self.following.get(1).is_some_and(|after| is_step(motion(&self.note, after)))
            && self.positions.first().is_some_and(|&(slice, _)| alone(slice));
        if from.is_none() && !to {
            return None;
        }
        let mut implied = NoteLine { implied_voice: true, ..self.clone() };
        if let Some(before) = from {
            implied.previous = Some(before);
            implied.previous_at = None;
            implied.before_previous = None;
        }
        if to {
            implied.following.remove(0);
            implied.positions.remove(0);
            implied.next_at = implied.positions.first().copied();
            implied.after_next_at = implied.positions.get(1).copied();
        }
        Some(implied)
    }

    /// Returns whether the line is the note's implied voice, read across the notes of the other voice
    /// (`in_implied_voice`).
    pub fn is_implied_voice(&self) -> bool {
        self.implied_voice
    }

    /// Returns whether the line strikes the note again at its own pitch, next, at a slice up to `index`.
    pub fn struck_again_by(&self, index: usize) -> bool {
        self.departure() == Motion::Same && self.next_at.is_some_and(|(slice, _)| slice <= index)
    }

    /// Returns the note.
    pub fn note(&self) -> SliceNote {
        self.note
    }

    /// Returns the notes of the line after the note, in order, as far as the look-ahead reaches.
    pub fn following(&self) -> &[SliceNote] {
        &self.following
    }

    /// Returns how the line approaches the note, at its onset.
    pub fn approach(&self) -> Motion {
        self.previous.map_or(Motion::Silence, |previous| motion(&previous, &self.note))
    }

    /// Returns how the line leaves the note.
    pub fn departure(&self) -> Motion {
        self.following.first().map_or(self.end, |next| motion(&self.note, next))
    }

    /// Returns the kind of nonchord tone the note makes, if any. `held_into_chord` says whether the note is
    /// held from before the chord began, which approaches it by the same tone, and `began_as_chord_tone`
    /// whether its pitch class was a member of the chord sounding where the line began to sound it
    /// (`pedal_onset`), as a pedal point's is.
    /// A note held into the chord may also make a figure by its own approach, since a tone can be a
    /// nonchord tone for only a portion of its duration (Kostka, Payne and Almén 2023, p. 185).
    pub fn kind(&self, held_into_chord: bool, began_as_chord_tone: bool) -> Option<NonchordKind> {
        let is_held = held_into_chord || self.approach() == Motion::Same;
        let from_same_tone = if is_held { self.same_tone_kind() } else { None };
        let is_pedal = began_as_chord_tone && (held_into_chord || self.held || self.continues_pitch_class);
        from_same_tone.or_else(|| self.moving_kind()).or(is_pedal.then_some(NonchordKind::PedalPoint))
    }

    /// Returns the kind of a note approached by the same tone.
    fn same_tone_kind(&self) -> Option<NonchordKind> {
        match self.departure() {
            Motion::Step(-1) => Some(NonchordKind::Suspension),
            Motion::Step(_) => Some(NonchordKind::Retardation),
            _ if self.resolves_down_later() => Some(NonchordKind::EmbellishedSuspension),
            _ => None,
        }
    }

    /// Returns the kind of a note approached by step or leap.
    fn moving_kind(&self) -> Option<NonchordKind> {
        use Motion::{Leap, Same, Step};
        match (self.approach(), self.departure()) {
            (Step(into), Step(out)) if into == out => Some(NonchordKind::PassingTone),
            (Step(_), Step(_)) => Some(NonchordKind::NeighboringTone),
            (Step(_) | Leap(_), Same) => Some(NonchordKind::Anticipation),
            (Step(_), Leap(_)) if self.opens_neighbor_group() => Some(NonchordKind::NeighborGroup),
            (Step(into), Leap(out)) if into != out => Some(NonchordKind::EscapeTone),
            (Step(_), Leap(_)) => Some(NonchordKind::IncompleteNeighbor),
            (Leap(_), Step(_)) if self.closes_neighbor_group() => Some(NonchordKind::NeighborGroup),
            (Leap(_), Step(_)) => Some(NonchordKind::Appoggiatura),
            _ => None,
        }
    }

    /// Returns whether the line, after leaving the note, comes back on the note after to a note a step from it,
    /// as a line leaping between the two voices of a compound melody does.
    pub fn comes_back_by_step(&self) -> bool {
        self.following.get(1).is_some_and(|later| matches!(motion(&self.note, later), Motion::Step(_)))
    }

    /// Returns whether the note and the note its line leaps to next are the two neighbours, one above and one
    /// below, of `pitch`: the neighbor group, which "embellishes a single pitch by sounding its upper and lower
    /// neighbors in succession (in either order)" (Kostka, Payne and Almén 2023, p. 217).
    pub fn neighbours(&self, pitch: &SliceNote) -> bool {
        let Some(leap_to) = self.following.first() else { return false };
        let steps = (motion(&self.note, pitch), motion(leap_to, pitch));
        matches!(motion(&self.note, leap_to), Motion::Leap(_))
            && matches!(steps, (Motion::Step(from_note), Motion::Step(from_leap)) if from_note != from_leap)
    }

    /// Returns whether the note is a chromatic passing or neighbor tone: a passing or neighboring tone whose line
    /// moves into or out of it by a chromatic semitone, to or from the same letter, as B♭–B♮–C (Kostka, Payne and
    /// Almén 2023, p. 187).
    pub fn is_chromatic_tone(&self) -> bool {
        let chromatic = |other: &SliceNote| {
            letter_index(other.tpc) == letter_index(self.note.tpc) && (other.midi - self.note.midi).abs() == 1
        };
        let kind = self.moving_kind();
        matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone))
            && (self.previous.as_ref().is_some_and(chromatic)
                || self.following.first().is_some_and(chromatic))
    }

    /// Returns whether the line goes on past the look-ahead after the notes followed.
    pub fn goes_on_beyond(&self) -> bool {
        self.end == Motion::Beyond
    }

    /// Returns whether a later note of the line within the look-ahead, after other tones, lies a step below.
    fn resolves_down_later(&self) -> bool {
        self.following.iter().skip(1).any(|later| motion(&self.note, later) == Motion::Step(-1))
    }

    /// Returns whether the note leaves a tone by step, leaps to a note that returns to that tone by step.
    fn opens_neighbor_group(&self) -> bool {
        let (Some(tone), [leap_to, back, ..]) = (self.previous, self.following.as_slice()) else {
            return false;
        };
        back.midi == tone.midi && matches!(motion(&tone, leap_to), Motion::Step(_))
    }

    /// Returns whether the note, reached by leap from a note that left a tone by step, returns to that tone by step.
    fn closes_neighbor_group(&self) -> bool {
        let (Some(tone), Some(left), Some(next)) =
            (self.before_previous, self.previous, self.following.first())
        else {
            return false;
        };
        next.midi == tone.midi && matches!(motion(&tone, &left), Motion::Step(_))
    }
}

/// Returns the motion from one note to the next: an augmented second counts as a step, as its spelling says.
pub fn motion(from: &SliceNote, to: &SliceNote) -> Motion {
    let semitones = to.midi - from.midi;
    let direction = semitones.signum() as i8;
    let letters = (letter_index(to.tpc) - letter_index(from.tpc)).rem_euclid(7);
    let is_adjacent_letter = letters == 1 || letters == 6;
    match semitones.abs() {
        0 => Motion::Same,
        1 | 2 => Motion::Step(direction),
        3 if is_adjacent_letter => Motion::Step(direction),
        _ => Motion::Leap(direction),
    }
}

/// Returns the note an `Adjacent` names, with its slice.
fn adjacent_note(slices: &[Slice], adjacent: Adjacent) -> Option<(usize, SliceNote)> {
    match adjacent {
        Adjacent::Note { slice, index } => Some((slice, slices[slice].notes[index])),
        Adjacent::Silence | Adjacent::Beyond => None,
    }
}

/// Returns where the notes of the line after the note are struck, up to `until`, and what ends them.
fn following(slices: &[Slice], index: usize, note: &SliceNote, until: f64) -> (Vec<(usize, usize)>, Motion) {
    let mut notes = Vec::new();
    let (mut at, mut current) = (index, *note);
    while notes.len() < MAX_FOLLOWING {
        match next_in_line(slices, at, &current, until) {
            Adjacent::Note { slice, index } => {
                (at, current) = (slice, slices[slice].notes[index]);
                notes.push((slice, index));
            }
            Adjacent::Silence => return (notes, Motion::Silence),
            Adjacent::Beyond => return (notes, Motion::Beyond),
        }
    }
    (notes, Motion::Beyond)
}

/// The longest rest, in quarter notes, across which a line is heard to go on as a pedal point when it continues a
/// pitch class.
const PEDAL_REST: f64 = 1.0;

/// Returns the note of the line before the note, across a rest of at most `max_rest`, if it has the note's pitch
/// class, with its slice.
fn previous_of_pitch_class(
    slices: &[Slice],
    index: usize,
    note: &SliceNote,
    max_rest: f64,
) -> Option<(usize, SliceNote)> {
    let previous = adjacent_note(slices, previous_across_rest(slices, index, note, max_rest))?;
    (previous.1.midi.rem_euclid(12) == note.midi.rem_euclid(12)).then_some(previous)
}

fn continues_pitch_class(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    previous_of_pitch_class(slices, index, note, PEDAL_REST).is_some()
}

/// Returns the slice where the line began to sound the note's pitch class, through notes of it struck again,
/// in any octave and across rests of any length, as a pedal point "may also contain rests" (Kostka, Payne and
/// Almén 2023, p. 211), with no length given (decision 3 of docs/design/listener-state.md).
pub fn pedal_onset(slices: &[Slice], index: usize, note: &SliceNote) -> usize {
    let (mut at, mut current) = (index, *note);
    loop {
        let onset = onset_index(slices, at, &current);
        match previous_of_pitch_class(slices, onset, &current, f64::INFINITY) {
            Some((slice, previous)) if slice < onset => (at, current) = (slice, previous),
            _ => return onset,
        }
    }
}

/// Reports whether the line's pitch class, followed back as `pedal_onset` follows it, crosses a rest longer than
/// `PEDAL_REST`, for tracing where a pedal point heard across any rest differs from one heard across short rests.
pub fn crosses_long_rest(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    let (mut at, mut current) = (index, *note);
    loop {
        let onset = onset_index(slices, at, &current);
        let near = previous_of_pitch_class(slices, onset, &current, PEDAL_REST);
        match previous_of_pitch_class(slices, onset, &current, f64::INFINITY) {
            Some((slice, previous)) if slice < onset && near.is_some() => (at, current) = (slice, previous),
            Some((slice, _)) => return slice < onset,
            None => return false,
        }
    }
}

#[cfg(test)]
mod tests;
