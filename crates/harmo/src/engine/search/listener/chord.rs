//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::{ChordSliceContext, SegmentTexture};
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::{Ruled, hear};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::rules::chord::in_texture::{PointsAway, points_away_in_texture, states_no_chord_in_texture};
use crate::rules::chord::line::{line_heard, line_in_texture, may_imply};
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

/// What the chord conditions read of a segment: with the texture on, where the segment began as well, since a
/// seventh chord's root and seventh are heard together from there (`condition::stated`).
type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool, Option<u32>);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns why the notes rule out those they rule out. A segment that opens
/// holds the bass held under it through octave restrikes (`held_bass_by_pitch_class`).
pub fn hear_all(pending: &mut Pending, moment: &Moment) -> ChordsHeard {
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
        let start = moment.layers.texture.as_ref().map(|_| segment.start);
        let key = (segment.chord, segment.held_bass, segment.members_heard, before, is_opening, start);
        let result = *judged.entry(key).or_insert_with(|| hear_segment(moment, segment, before));
        if let Ok(listening) = result {
            segment.listening = listening;
        }
        ruled.push(result.err());
    }
    super::chord_census::note_ruled(pending, &ruled);
    let line = match moment.layers.texture.as_deref() {
        Some(analysis) => line_in_texture(moment.slices, moment.index, analysis),
        None => line_heard(moment.slices, moment.index),
    };
    ChordsHeard { ruled, line, fired: Default::default() }
}

fn hear_segment(
    moment: &Moment,
    segment: &ChordSegment,
    before: ChordListening,
) -> Result<ChordListening, Ruled> {
    let is_opening = segment.start as usize == moment.index;
    let mut context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    context.members_heard = segment.members_heard;
    let analysis = moment.layers.texture.as_deref();
    let texture = analysis.map(|analysis| SegmentTexture { analysis, segment_start: segment.start as usize });
    let heard = hear(&context.in_texture(texture), before);
    if texture.is_some() && super::fires::is_on() && heard.is_ok() != hear(&context, before).is_ok() {
        let kind = if heard.is_ok() { "stated_keeps" } else { "stated_rules" };
        let begun = moment.slices[segment.start as usize].start;
        print_chord_fire(kind, begun, moment.slice().start, segment.chord);
    }
    heard
}

impl ChordsHeard {
    /// Reports whether a new chord, `chord`, may open after the hypothesis's segment before: where the notes
    /// point away from the chord held (`points_to_new_chord`). Where they state no chord, the harmony a line
    /// implies is unsettled among the chords that hold its notes (decision 13 of docs/design/listener-state.md):
    /// a new chord enters where a note struck lies outside the chord held, and only as one that holds every note
    /// of the line since its implied harmony came into play (`line_heard`), so that the options narrow as the line
    /// goes on and widen again only where it leaves no triad holding them all.
    pub fn enters(&self, moment: &Moment, hypothesis: &PendingKeyHypothesis, chord: Chord) -> bool {
        let read = entry_read(moment, hypothesis.previous);
        let enters = self.enters_on(moment, read, chord, self.line);
        if !enters && super::fires::is_on() {
            self.report_kept_out(moment, hypothesis.previous);
        }
        if super::fires::is_on() && moment.layers.texture.is_some() {
            let untextured = entry_read_in(moment, hypothesis.previous, None);
            let line = line_heard(moment.slices, moment.index);
            if enters != self.enters_on(moment, untextured, chord, line) {
                let kind = if enters { "entry_admits" } else { "entry_keeps_out" };
                print_chord_fire(kind, moment.slice().start, moment.slice().start, chord);
            }
        }
        enters
    }

    /// Reports whether `chord` may enter where the test of entry reads `read`, with the line heard `line`.
    fn enters_on(&self, moment: &Moment, read: EntryRead, chord: Chord, line: Option<u16>) -> bool {
        match read {
            EntryRead::Free => true,
            EntryRead::PointsAway(points) => points && line.is_none_or(|line| may_imply(chord, line)),
            EntryRead::ByVoices(classes) => classes & !member_classes(chord) == 0,
            EntryRead::Implied(before) => fits_better(moment.slices, moment.index, chord, before),
        }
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
    /// With the texture on, where only implied voices heard at the slice point away from the chord held, the pitch
    /// classes of those outside it: a new chord enters there only as one that holds them, so that the chord the
    /// arpeggio states is told by the notes heard together, not by one note (decision 37).
    ByVoices(u16),
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    entry_read_in(moment, previous, moment.layers.texture.as_deref())
}

/// Returns what the test of a new chord's entry reads, reading the notes heard in `texture` where it is given.
fn entry_read_in(moment: &Moment, previous: KeyHypothesisId, texture: Option<&TextureAnalysis>) -> EntryRead {
    if previous == KeyHypothesisId::NONE {
        return EntryRead::Free;
    }
    let before = moment.layers.segment(previous).heard.chord;
    if is_on(Alternative::ImpliedBefore) && states_no_chord(moment.slices, moment.index) {
        return EntryRead::Implied(before);
    }
    let (slices, index) = (moment.slices, moment.index);
    if let Some(analysis) = texture {
        return entry_read_in_texture(slices, index, before, analysis);
    }
    if states_no_chord(slices, index) {
        return EntryRead::PointsAway(strikes_outside(&slices[index], before));
    }
    EntryRead::PointsAway(points_to_new_chord(slices, index, before))
}

/// Returns what the test of a new chord's entry reads where it reads the notes heard (decision 37): whether the
/// notes heard state no chord (`states_no_chord_in_texture`), and if they do not, what points away from the chord held
/// among them (`points_away_in_texture`).
fn entry_read_in_texture(
    slices: &[Slice],
    index: usize,
    before: Chord,
    analysis: &TextureAnalysis,
) -> EntryRead {
    if index > 0 && states_no_chord_in_texture(slices, index, analysis) {
        return EntryRead::PointsAway(strikes_outside(&slices[index], before));
    }
    match points_away_in_texture(slices, index, before, analysis) {
        PointsAway::No => EntryRead::PointsAway(false),
        PointsAway::Yes => EntryRead::PointsAway(true),
        PointsAway::ByVoices(classes) => EntryRead::ByVoices(classes),
    }
}

/// Returns the pitch classes of the chord's members, one bit each.
fn member_classes(chord: Chord) -> u16 {
    chord.members().fold(0u16, |set, tpc| set | 1 << crate::pitch::pitch_class(tpc))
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

/// Prints one place where reading the texture fires, naming the chord by its root and quality, with
/// `HARMO_LISTENER_FIRES` set: `FIRE KIND START AT CHORD`.
pub fn print_chord_fire(kind: &str, start: f64, at: f64, chord: Chord) {
    eprintln!("FIRE {kind} {start} {at} {}{:?}", crate::pitch::tpc_name(chord.root), chord.quality);
}
