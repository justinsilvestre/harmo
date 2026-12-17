//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::change::heard::{Ahead, Texture};
use crate::rules::chord::condition::{Ruled, hear};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::rules::chord::line::{line_heard, may_imply};
use crate::score::slicing::Slice;
use crate::score::texture::TextureAnalysis;
use crate::score::thin_texture::MOST_SOUNDING_TOGETHER;
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// What the chord conditions found at a slice.
pub struct ChordsHeard {
    /// For each chord hypothesis proposed, why the notes rule it out, if they do.
    pub ruled: Vec<Option<Ruled>>,
    /// Where the notes state no chord, the pitch classes of the line since its implied harmony came into play
    /// (`line_heard`).
    pub line: Option<u16>,
    /// The kinds of entry test that have kept a chord out at the slice, one bit each, for `fires`.
    fired: std::cell::Cell<u8>,
}

/// What a chord's hearing at a slice depends on: with the texture read, where the chord began as well.
type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool, Option<u32>);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns why the notes rule out those they rule out. A segment that opens
/// holds the bass held under it through octave restrikes (`held_bass_by_pitch_class`). Where `texture` is given,
/// the test of a change reads the notes it hears; where `voices` is given, the notes outside a chord are judged
/// within the implied voices it finds.
pub fn hear_all(
    pending: &mut Pending,
    moment: &Moment,
    texture: Option<&TextureAnalysis>,
    voices: Option<&TextureAnalysis>,
) -> ChordsHeard {
    let ahead = texture.map(|analysis| (analysis, Ahead::at(analysis, moment.slices, moment.index)));
    let mut judged: HashMap<Heard, Result<ChordListening, Ruled>> = HashMap::new();
    let mut ruled = Vec::with_capacity(pending.chord.hypotheses.len());
    for hypothesis in &mut pending.chord.hypotheses {
        let segment = &mut hypothesis.unit;
        let is_opening = segment.start as usize == moment.index;
        if is_opening && hypothesis.parent != ChordHypothesisId::NONE {
            let previous = &moment.layers.chord.get(hypothesis.parent).unit;
            segment.held_bass = held_bass_by_pitch_class(previous, segment.chord, moment);
        }
        let before = if is_opening { ChordListening::default() } else { segment.listening };
        let began = ahead.as_ref().map(|_| segment.start);
        let key = (segment.chord, segment.held_bass, segment.members_heard, before, is_opening, began);
        let texture = ahead.as_ref().map(|(analysis, ahead)| Texture {
            analysis,
            ahead,
            chord_began: segment.start as usize,
        });
        let result = *judged
            .entry(key)
            .or_insert_with(|| hear_segment(moment, segment, before, (texture.as_ref(), voices)));
        if let Ok(listening) = result {
            segment.listening = listening;
        }
        ruled.push(result.err());
    }
    super::chord_census::note_ruled(pending, &ruled);
    ChordsHeard { ruled, line: line_heard(moment.slices, moment.index), fired: Default::default() }
}

fn hear_segment(
    moment: &Moment,
    segment: &ChordSegment,
    before: ChordListening,
    (texture, voices): (Option<&Texture>, Option<&TextureAnalysis>),
) -> Result<ChordListening, Ruled> {
    let is_opening = segment.start as usize == moment.index;
    let mut context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    context.members_heard = segment.members_heard;
    let heard = hear(&context, before, voices, texture);
    if (texture.is_some() || voices.is_some()) && super::fires::is_on() {
        report_change(&context, before, heard.is_ok(), segment.start);
    }
    heard
}

/// Prints where the conditions reading the texture keep a chord that the conditions reading the notes sounding
/// along the lines rule out (`change_keeps`), or rule out one they keep (`change_rules`), with
/// `HARMO_LISTENER_FIRES` set.
fn report_change(context: &ChordSliceContext, before: ChordListening, kept: bool, start: u32) {
    let kind = match (kept, hear(context, before, None, None).is_ok()) {
        (true, false) => "change_keeps",
        (false, true) => "change_rules",
        _ => return,
    };
    let mut members = context.chord.members().map(crate::pitch::pitch_class);
    let (root, third) = (members.next().unwrap_or(0), members.next().unwrap_or(0));
    let begun = context.slices[start as usize].start;
    eprintln!("FIRE {kind} {begun} {} {root}:{third}", context.slice.start);
}

impl ChordsHeard {
    /// Reports whether a new chord, `chord`, may open after the hypothesis's segment before: where the notes
    /// point away from the chord held (`points_to_new_chord`). Where they state no chord, the harmony a line
    /// implies is unsettled among the chords that hold its notes (decision 13 of docs/design/listener-state.md):
    /// a new chord enters where a note struck lies outside the chord held, and only as one that holds every note
    /// of the line since its implied harmony came into play (`line_heard`), so that the options narrow as the line
    /// goes on and widen again only where it leaves no triad holding them all.
    pub fn enters(&self, moment: &Moment, hypothesis: &PendingKeyHypothesis, chord: Chord) -> bool {
        let enters = match entry_read(moment, hypothesis.previous) {
            EntryRead::Free => true,
            EntryRead::PointsAway(points) => points && self.line.is_none_or(|line| may_imply(chord, line)),
            EntryRead::Implied(before) => fits_better(moment.slices, moment.index, chord, before),
        };
        if !enters && super::fires::is_on() {
            self.report_kept_out(moment, hypothesis.previous);
        }
        enters
    }

    /// Prints, once a slice for each kind, where a chord is kept from entering that the test of entry let in before
    /// its two conditions: any chord where the notes state no chord, and a new bass alone elsewhere.
    fn report_kept_out(&self, moment: &Moment, previous: KeyHypothesisId) {
        let (slices, index) = (moment.slices, moment.index);
        let before = moment.layers.segment(previous).heard.chord;
        let kind = match states_no_chord(slices, index) {
            true => 0,
            false if !points_to_new_chord(slices, index, before) && bass_moves(slices, index) => 1,
            false => return,
        };
        if self.fired.get() & 1 << kind == 0 {
            self.fired.set(self.fired.get() | 1 << kind);
            super::fires::print_entry(["entry_line", "entry_restated"][kind], slices[index].start);
        }
    }
}

/// Reports whether the lowest note is struck at the slice on another pitch class than the lowest before it.
fn bass_moves(slices: &[Slice], index: usize) -> bool {
    let lowest = |slice: &Slice| slice.notes.first().map(|note| note.midi.rem_euclid(12));
    let struck = slices[index].notes.first().is_some_and(|note| note.attacked);
    index > 0 && struck && lowest(&slices[index]) != lowest(&slices[index - 1])
}

/// What the test of a new chord's entry (`ChordsHeard::enters`) reads of the history the chord opens after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryRead {
    /// Nothing: the chord opens the piece.
    Free,
    /// Whether the notes point away from the chord held.
    PointsAway(bool),
    /// The chord held, where the notes state no chord and the trial of decision 13's alternative is on: a new
    /// chord enters only where the notes fit it better than the chord held, as `chord.implied_harmony` decided.
    Implied(Chord),
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    if previous == KeyHypothesisId::NONE {
        return EntryRead::Free;
    }
    let before = moment.layers.segment(previous).heard.chord;
    if is_on(Alternative::ImpliedBefore) && states_no_chord(moment.slices, moment.index) {
        return EntryRead::Implied(before);
    }
    let (slices, index) = (moment.slices, moment.index);
    if states_no_chord(slices, index) {
        return EntryRead::PointsAway(strikes_outside(&slices[index], before));
    }
    EntryRead::PointsAway(points_to_new_chord(slices, index, before))
}

/// Reports whether a note struck at the slice lies outside the chord: where the notes state no chord, the note of
/// the line that a chord held lacks is what points away from it.
fn strikes_outside(slice: &Slice, chord: Chord) -> bool {
    slice.notes.iter().any(|note| note.attacked && chord.member_index_enharmonic(note.tpc).is_none())
}

/// How far ahead the notes are read for the harmony a line implies, in quarter notes, as `chord.implied_harmony`
/// reads them.
const IMPLIED_SPAN: f64 = 2.0;

/// Reports whether the notes from the slice over the next two quarter notes, while no more than two pitch
/// classes sound together, fit `chord` better than `before`: the share of their sounding time that the chord's
/// members take.
fn fits_better(slices: &[Slice], index: usize, chord: Chord, before: Chord) -> bool {
    let end = slices[index].start + IMPLIED_SPAN;
    let classes =
        |slice: &Slice| slice.notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
    let is_thin = |slice: &Slice| classes(slice).count_ones() <= MOST_SOUNDING_TOGETHER;
    let line = slices[index..].iter().take_while(|slice| slice.start < end && is_thin(slice));
    let (mut fit, mut fit_before) = (0.0, 0.0);
    for slice in line {
        let time = (slice.start + slice.duration).min(end) - slice.start;
        let share = |chord: Chord| {
            let members = slice.notes.iter().filter(|note| chord.member_index_enharmonic(note.tpc).is_some());
            members.count() as f64 / slice.notes.len().max(1) as f64
        };
        fit += time * share(chord);
        fit_before += time * share(before);
    }
    fit > fit_before + 1e-9
}
