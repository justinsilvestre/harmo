//! The evidence that the notes heard by the report point give for a chord or a key at a moment, from which
//! `offers::evidence` chooses the readings offered.

use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::heard::Heard;
use crate::offers::added::figure::BEAT_LEVEL;
use crate::offers::offer::pool::member_bass;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::arrival;
use crate::score::slicing::Slice;
use crate::score::thin_texture::{MOST_SOUNDING_TOGETHER, states_chord};
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode, all_keys};
use crate::theory::label::Label;
use crate::theory::pitch_class_fit::{PcSet, PcWeights, fit};

/// How far below the best-fitting chord a chord with evidence may fit the notes, per unit of sounding duration.
const FIT_TOLERANCE: f64 = 0.25;

/// How far after the moment, in quarter notes, the notes of a reading's segment count as evidence for its chord:
/// time for a suspension or appoggiatura on the beat to resolve, and the lag at which `analyze` and the viewer show
/// the readings offered.
const LOOK_AHEAD: f64 = 2.0;

/// How many quarter notes before the moment the notes heard count as evidence for a key.
const KEY_WINDOW: f64 = 8.0;

/// The chord qualities against which a chord's fit is compared.
const QUALITIES: [Quality; 9] = [
    Quality::Major,
    Quality::Minor,
    Quality::Diminished,
    Quality::Augmented,
    Quality::DominantSeventh,
    Quality::MinorSeventh,
    Quality::MajorSeventh,
    Quality::DiminishedSeventh,
    Quality::HalfDiminishedSeventh,
];

/// How long each pitch class sounds in a stretch of music, and the spellings sounding there.
type Window = (PcWeights, Vec<Tpc>);

/// The notes of a moment: those of its slice and of its beat up to the report point, with the lowest notes since
/// the beat began.
pub struct MomentNotes {
    windows: [Window; 2],
    /// The first and last slice of each window: the moment's slice, and its beat up to the report point.
    spans: [(usize, usize); 2],
    lowest: Vec<u8>,
    /// Where nothing sounds from the beat's onset to the moment, the lowest note and the notes of the last slice
    /// before that sounded: what is heard through the rest.
    before_silence: Option<(u8, Window)>,
    /// The last slice that sounded before the rest, where `before_silence` is.
    before_silence_at: Option<usize>,
    /// Whether a chord that another fits as well is left unsettled rather than stated (`states`), as in the search
    /// that holds a listener state.
    leaves_ties_unsettled: bool,
}

impl MomentNotes {
    pub fn of(heard: &Heard) -> MomentNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let onset = beat_onset(slices, now);
        let end = (now + 1..=heard.last())
            .find(|&i| slices[i].metric_level >= BEAT_LEVEL)
            .unwrap_or(heard.last() + 1);
        let lowest: Vec<u8> =
            (onset..=now).filter_map(|i| slices[i].bass()).map(|n| pitch_class(n.tpc)).collect();
        let last_sounding =
            (0..onset).rev().find(|&i| slices[i].bass().is_some()).filter(|_| lowest.is_empty());
        let before_silence = last_sounding
            .and_then(|i| slices[i].bass().map(|n| (pitch_class(n.tpc), span_notes(slices, i, i))));
        let windows = [span_notes(slices, now, now), span_notes(slices, onset, end - 1)];
        let leaves_ties_unsettled = heard.merged().at_every_slice;
        let spans = [(now, now), (onset, end - 1)];
        let before_silence_at = last_sounding;
        MomentNotes { windows, spans, lowest, before_silence, before_silence_at, leaves_ties_unsettled }
    }

    /// Reports whether the notes of the moment's slice state the reading's chord: its root, third and any seventh
    /// sound there spelled as the chord spells them, its bass is the lowest note sounding, and it fits the slice's
    /// notes better than any other chord on a note sounding there. A reading held far from the best score needs
    /// this much, since the notes of a beat or a segment, with their passing notes and suspensions, support too many
    /// chords. In the search that holds a listener state, where another chord fits as well, as the major and the
    /// augmented triad fit E♭ and G alike, the slice leaves the chord unsettled among them rather than stating it
    /// (docs/design/listener-state.md, principle 2).
    pub fn states(&self, chord: Chord, bass: Tpc) -> bool {
        let slice = &self.windows[0];
        let is_spelled =
            chord.members().enumerate().filter(|&(i, _)| i != 2).all(|(_, m)| slice.1.contains(&m));
        let is_stated = match self.leaves_ties_unsettled {
            true => settles(chord, slice),
            false => fits_within(chord, slice, 0.0),
        };
        self.lowest.last() == Some(&pitch_class(bass)) && is_spelled && is_stated
    }

    /// Reports whether the notes heard of a reading's chord support it: its root, third and any seventh sound, it
    /// fits them nearly as well as the best chord on a note sounding there, and its bass sounds lowest. The notes are
    /// those of the moment's slice, of its beat, or of the reading's segment from its start up to the report point,
    /// at most `LOOK_AHEAD` after the moment, so that a suspension or appoggiatura at the moment is heard with its
    /// resolution, as the bench's listener hears it; the bass counts as heard where it sounds lowest in any of them,
    /// where it was struck as the lowest note when the segment began, or where it is remembered below the notes
    /// sounding.
    pub fn support_so_far(&self, heard: &Heard, hypothesis: KeyHypothesisId, label: &Label) -> bool {
        let Some(segment) = heard.segment_at(hypothesis, heard.now()) else { return false };
        let (slices, now) = (heard.slices(), heard.now());
        let start = (segment.heard.start as usize).min(now);
        let end = segment_end(heard, &segment, now);
        let class = pitch_class(label.bass());
        let is_lowest = |i: usize| slices[i].bass().is_some_and(|b| pitch_class(b.tpc) == class);
        let remembered = heard.bass_memory(now).and_then(|m| m.held).map(|b| pitch_class(b.tpc));
        let is_bass_heard =
            self.is_bass_lowest(label) || (start..=end).any(is_lowest) || remembered == Some(class);
        let chord = label.chord();
        is_bass_heard
            && (self.windows.iter().any(|window| fits_nearly_best(chord, window))
                || fits_nearly_best(chord, &span_notes(slices, start, end)))
    }

    /// Returns the chords on the notes sounding in the slice, each over the lowest of its members there, that
    /// sound at least three members in the slice, fit nearly as well as the best chord in both windows, and that the
    /// slice states (`states`).
    pub fn spelled_chords(&self, heard: &Heard) -> Vec<(Chord, Tpc)> {
        let slice = &heard.slices()[heard.now()];
        let classes: PcSet = slice.notes.iter().fold(0, |set, n| set | 1 << pitch_class(n.tpc));
        let members_sounding =
            |chord: Chord| chord.members().filter(|&m| classes & (1 << pitch_class(m)) != 0).count();
        let bass_of = |chord: Chord| {
            let lowest = *self.lowest.last()?;
            chord.members().find(|&m| pitch_class(m) == lowest)
        };
        chords_on(&self.windows[0].1)
            .filter(|&chord| members_sounding(chord) >= 3)
            .filter(|&chord| self.windows.iter().all(|window| fits_nearly_best(chord, window)))
            .filter_map(|chord| Some((chord, bass_of(chord)?)))
            .filter(|&(chord, bass)| self.states(chord, bass))
            .collect()
    }

    /// Reports whether the notes heard bear out a history's reading of the moment (`hypothesis`, reading `label`),
    /// as they bear out a reading the listener holds there (docs/design/listener-state.md, "Which chord sounds"):
    /// its bass is the bass heard at the moment (`is_bass_heard`), or, where the lowest note is no member of its
    /// chord, the member of it last heard lowest since the chord began (`member_bass`; decision 21); and the members
    /// that identify its chord sound in the moment's slice, in its beat up to the report point, or over the span of
    /// the chord as that history heard it, from where the chord began to where it ended or the report point, since
    /// "some (or all) of the chord tones may appear in succession" (Burstein and Straus 2014, p. 125). Where the
    /// moment falls in a rest, from the beat's onset on, the notes of the last slice that sounded before it, with
    /// its lowest note as the bass, are what is heard there. The bass of an accompaniment figure over the chord, the
    /// member of it lowest in register among the notes sounding lowest in the moment's beat, is heard as its bass
    /// throughout the beat (`member_bass::lowest_in_span`; decision 25). A reading that named the
    /// chord as it stood before its bass, third or seventh sounded names a reading that the notes have since
    /// sharpened past, and so has left play (principle 4). How well the chord fits the notes beside other chords decides nothing: which chord the notes
    /// identify is likelier is a tendency (Temperley 2001, p. 153).
    pub fn bear_out_past(
        &self,
        heard: &Heard,
        (hypothesis, end): (KeyHypothesisId, Option<usize>),
        label: &Label,
    ) -> bool {
        let segment = heard.segment_at(hypothesis, heard.now());
        let own = segment.map(|segment| chord_span(heard, (hypothesis, end), &segment));
        let member = || member_bass::of(heard, hypothesis, *label);
        self.bear_out_within(heard, label, &member, own)
    }

    /// Reports whether the notes heard bear out a history's reading of the moment as `bear_out_past` does, with the
    /// span of its chord given: where the chord began in that history, to where it ended on one of its futures or
    /// the report point (`offer::pool::futures`).
    pub fn bear_out_over(&self, heard: &Heard, label: &Label, own: (usize, usize)) -> bool {
        let member = || member_bass::since(heard, *label, own.0);
        self.bear_out_within(heard, label, &member, Some(own))
    }

    /// Reports whether the notes heard bear out a reading as far as they go, where they bear out no reading of the
    /// moment in full (`Alternative::OfferByRoot`): its bass is the bass heard, as `bear_out_over` asks, and its
    /// root has sounded in the moment's slice, its beat or the span of its chord. A chord whose third has not yet
    /// sounded is held as "a chord on D", one less specific reading that sharpens as the music goes on
    /// (docs/design/listener-state.md, principle 4); the members not yet heard are what is open. It is asked only
    /// where the notes state a chord: where they state none, the harmony they imply is "not fully stated"
    /// (Temperley 2001, p. 159), its root often among the notes left unsounded, and none is left out by them.
    pub fn bear_out_root_over(&self, heard: &Heard, label: &Label, own: (usize, usize)) -> bool {
        let member = || member_bass::since(heard, *label, own.0);
        let spans =
            [Some(self.spans[0]), Some(self.spans[1]), self.before_silence_at.map(|at| (at, at)), Some(own)];
        let real = || member_bass::lowest_in_span(heard, *label, self.spans[1]);
        let root = 1 << pitch_class(label.chord().root);
        let is_root_heard = |span| classes_of(heard.slices(), span) & root != 0;
        (self.is_bass_heard(heard, label) || member() == Some(label.bass()) || real() == Some(label.bass()))
            && spans.into_iter().flatten().any(is_root_heard)
    }

    fn bear_out_within(
        &self,
        heard: &Heard,
        label: &Label,
        member: &dyn Fn() -> Option<Tpc>,
        own: Option<(usize, usize)>,
    ) -> bool {
        let spans =
            [Some(self.spans[0]), Some(self.spans[1]), self.before_silence_at.map(|at| (at, at)), own];
        let real = || member_bass::lowest_in_span(heard, *label, self.spans[1]);
        let is_identified = |span| identifying_members_sound(label.chord(), classes_of(heard.slices(), span));
        let is_settled = || own.is_some_and(|own| is_tonic_after_dominant(heard.slices(), label, own.0));
        (self.is_bass_heard(heard, label) || member() == Some(label.bass()) || real() == Some(label.bass()))
            && (spans.into_iter().flatten().any(is_identified) || {
                let settled = is_settled();
                if settled && crate::engine::search::listener::fires::is_on() {
                    let at = heard.slices()[heard.now()].start;
                    crate::engine::search::listener::fires::print("tonic_settled", at, at, Some(label.key));
                }
                settled
            })
    }

    /// Reports whether a reading's bass is the bass heard at the moment: the lowest note sounding, or, in a rest,
    /// the lowest note of the last slice that sounded, or the bass remembered below the notes sounding
    /// (`memory.bass`).
    pub fn is_bass_heard(&self, heard: &Heard, label: &Label) -> bool {
        let class = pitch_class(label.bass());
        let remembered =
            heard.bass_memory(heard.now()).and_then(|m| m.remembered).map(|b| pitch_class(b.tpc));
        let lowest = self.lowest.last().copied().or(self.before_silence.as_ref().map(|(lowest, _)| *lowest));
        lowest == Some(class) || remembered == Some(class)
    }

    /// Reports whether the notes of the moment itself support the reading's chord: its bass is the lowest note
    /// sounding at the moment, and it fits the notes of the moment's slice or beat nearly as well as any chord.
    /// For diagnosis.
    pub fn supports_at_moment(&self, label: &Label) -> bool {
        self.lowest.last() == Some(&pitch_class(label.bass()))
            && self.windows.iter().any(|window| fits_nearly_best(label.chord(), window))
    }

    fn is_bass_lowest(&self, label: &Label) -> bool {
        self.lowest.contains(&pitch_class(label.bass()))
    }
}

/// Reports whether the notes heard support the chord of a reading held at the moment: for a reading `near` the best
/// score, from its segment so far (`support_so_far`); for one further from it, as the moment's slice states it.
pub fn chord_has_evidence(heard: &Heard, hypothesis: KeyHypothesisId, label: &Label, near: bool) -> bool {
    let notes = MomentNotes::of(heard);
    if near {
        notes.support_so_far(heard, hypothesis, label)
    } else {
        notes.states(label.chord(), label.bass())
    }
}

/// Reports whether, at some point of the moment's slice, the notes within a quarter note on either side, up to the
/// report point, state no chord: at most two pitch classes sound together, and no three pitch classes of a triad,
/// nor the root, third and seventh of a dominant seventh, sound among them. This is the test by which the bench
/// sets such moments apart (`thin_texture`), applied to the notes heard by the report point.
pub fn states_no_chord(heard: &Heard) -> bool {
    let (slices, now) = (heard.slices(), heard.now());
    let (start, end) = (slices[now].start, slices[now].start + slices[now].duration);
    let near: Vec<(f64, f64, u16)> = slices[..=heard.last()]
        .iter()
        .filter(|s| s.start < end + 1.0 && s.start + s.duration > start - 1.0)
        .map(|s| {
            (s.start, s.start + s.duration, s.notes.iter().fold(0, |set, n| set | 1 << pitch_class(n.tpc)))
        })
        .collect();
    let is_thin_at = |at: f64| {
        let around = near.iter().filter(|(from, to, _)| *from < at + 1.0 && *to > at - 1.0);
        let (all, together) =
            around.fold((0u16, 0), |(all, most), (_, _, m)| (all | m, most.max(m.count_ones())));
        all != 0 && together <= MOST_SOUNDING_TOGETHER && !states_chord(all)
    };
    let frames = ((end - start) / 0.125).ceil().max(1.0) as usize;
    (0..frames).any(|frame| is_thin_at(start + frame as f64 * 0.125))
}

/// The notes heard over the 8 quarter notes before the moment, up to the report point, as evidence for keys.
pub struct KeyEvidence {
    notes: Vec<(Tpc, f64)>,
    best: f64,
}

impl KeyEvidence {
    pub fn of(heard: &Heard) -> KeyEvidence {
        let slices = heard.slices();
        let from = slices[heard.now()].start - KEY_WINDOW;
        let notes = slices[..=heard.last()]
            .iter()
            .filter(|s| s.start + s.duration > from)
            .flat_map(|s| s.notes.iter().map(move |n| (n.tpc, s.duration)))
            .collect();
        let mut evidence = KeyEvidence { notes, best: 0.0 };
        evidence.best = all_keys().iter().map(|&key| evidence.share(key)).fold(0.0, f64::max);
        evidence
    }

    /// Reports whether the notes lie in the key's scale as much as in any key's.
    pub fn supports(&self, key: Key) -> bool {
        self.share(key) >= self.best
    }

    /// Returns the share of the sounding duration taken by notes of the key's scale.
    fn share(&self, key: Key) -> f64 {
        crate::engine::unscored::touched("key scale share");
        let total: f64 = self.notes.iter().map(|n| n.1).sum();
        let inside: f64 = self.notes.iter().filter(|n| key.is_scale_tone(n.0)).map(|n| n.1).sum();
        if total > 0.0 { inside / total } else { 0.0 }
    }
}

/// Returns the last slice of a segment heard by the report point, at most `LOOK_AHEAD` after the moment.
fn segment_end(heard: &Heard, segment: &KeySegment, now: usize) -> usize {
    let slices = heard.slices();
    let start = segment.heard.start as usize;
    let end_time = (slices[start].start + segment.heard.duration).min(slices[now].start + LOOK_AHEAD);
    (now..=heard.last()).take_while(|&i| slices[i].start < end_time - 1e-9).last().unwrap_or(now)
}

fn beat_onset(slices: &[Slice], now: usize) -> usize {
    (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now)
}

/// Returns how long each pitch class sounds from slice `start` to slice `end`, and the spellings sounding there.
fn span_notes(slices: &[Slice], start: usize, end: usize) -> Window {
    let mut weights = [0.0; 12];
    let mut spelled = Vec::new();
    for slice in &slices[start..=end] {
        let mut seen: PcSet = 0;
        for note in &slice.notes {
            let class = pitch_class(note.tpc);
            if seen & (1 << class) == 0 {
                weights[class as usize] += slice.duration;
                seen |= 1 << class;
            }
            if !spelled.contains(&note.tpc) {
                spelled.push(note.tpc);
            }
        }
    }
    (weights, spelled)
}

fn chords_on(roots: &[Tpc]) -> impl Iterator<Item = Chord> + '_ {
    roots.iter().flat_map(|&root| QUALITIES.iter().map(move |&q| Chord::new(root, q)))
}

fn set_of(chord: Chord) -> PcSet {
    chord.members().fold(0, |set, tpc| set | 1 << pitch_class(tpc))
}

/// Reports whether the members that identify a chord sound among `classes`: its root, third and any seventh, and
/// its fifth unless that is the perfect fifth, the one member that may be left out (Kostka, Payne and Almén 2023,
/// pp. 82, 121). An augmented triad without its raised fifth sounds as the major triad on its root, and a
/// diminished triad without its diminished fifth as the minor triad, so that E–G is no diminished triad on E.
fn identifying_members_sound(chord: Chord, classes: PcSet) -> bool {
    let root = pitch_class(chord.root);
    let is_perfect_fifth = |tpc: Tpc| (pitch_class(tpc) + 12 - root) % 12 == 7;
    let sounds = |tpc: Tpc| classes & 1 << pitch_class(tpc) != 0;
    chord.members().enumerate().all(|(i, member)| sounds(member) || (i == 2 && is_perfect_fifth(member)))
}

/// Reports whether a reading names the tonic triad of its key, over its root, where the chord began at slice `start`
/// on a bass that reached that root from its dominant (`arrival::tonic_reached`), with
/// `Alternative::TonicSettledByDominant` on. "The chord before can also settle an incomplete chord: the listener
/// recognizes the sonority as representing a I6 because it follows a V chord" (KPA p. 122), and at a cadence "the I
/// chord begins as soon as the tonic note is reached in the bass" (p. 198), so the tonic's bass bears it out there
/// before its third sounds above the dominant's suspensions.
fn is_tonic_after_dominant(slices: &[Slice], label: &Label, start: usize) -> bool {
    let quality = match label.key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    let is_tonic = label.tonicized.is_none()
        && label.root == label.key.tonic
        && label.inversion == 0
        && label.quality == quality;
    is_on(Alternative::TonicSettledByDominant)
        && is_tonic
        && arrival::tonic_reached(slices, start)
            .is_some_and(|tonic| pitch_class(tonic) == pitch_class(label.root))
}

/// The pitch classes sounding from slice `first` to slice `last`.
fn classes_of(slices: &[Slice], (first, last): (usize, usize)) -> PcSet {
    slices[first..=last]
        .iter()
        .flat_map(|slice| slice.notes.iter())
        .fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// Returns the first and last slice of the chord that the history of `hypothesis` holds at the moment
/// (`segment`), as that history heard it: from where the chord began to the slice before its next chord began.
/// Where the history still holds that chord at its last slice, the chord goes on as far as `end`, the last slice to
/// which it goes on in some history that grows from it (`OfferPool::chord_end`): a past merged into a state before
/// the report point goes on as that state does, not to the report point whatever the state hears after it.
pub fn chord_span(
    heard: &Heard,
    (hypothesis, end): (KeyHypothesisId, Option<usize>),
    segment: &KeySegment,
) -> (usize, usize) {
    let (now, start) = (heard.now(), segment.heard.start);
    if let Some(end) = end.filter(|_| heard.segment(hypothesis).heard.start == start) {
        return ((start as usize).min(now), end.clamp(now, heard.last()));
    }
    let ends_after = |i: usize| heard.segment_at(hypothesis, i).is_none_or(|s| s.heard.start != start);
    let next = (now + 1..=heard.last()).find(|&i| ends_after(i));
    ((start as usize).min(now), next.map_or(heard.last(), |next| next - 1))
}

/// Reports whether a chord fits the window's notes better than any chord of other pitch classes on a note sounding
/// there, with its root, third and any seventh sounding.
fn settles(chord: Chord, window: &Window) -> bool {
    crate::engine::unscored::touched("chord fit compared");
    if !fits_within(chord, window, 0.0) {
        return false;
    }
    let own = fit(set_of(chord), &window.0);
    let others = chords_on(&window.1).filter(|other| set_of(*other) != set_of(chord));
    others.map(|other| fit(set_of(other), &window.0)).all(|other| other < own - 1e-9)
}

/// Reports whether the chord's root, third and any seventh sound in the window, and it fits the window's notes
/// within `FIT_TOLERANCE` of the best chord on a note sounding there, per unit of sounding duration.
fn fits_nearly_best(chord: Chord, window: &Window) -> bool {
    crate::engine::unscored::touched("chord fit compared");
    fits_within(chord, window, FIT_TOLERANCE)
}

/// Reports whether the root, third and any seventh of a chord sound in a window, and it fits the window's notes
/// within `tolerance` per unit of sounding duration of the best-fitting chord on a note sounding there.
fn fits_within(chord: Chord, (weights, spelled): &Window, tolerance: f64) -> bool {
    crate::engine::unscored::touched("chord fit compared");
    let total: f64 = weights.iter().sum();
    let sounds = |tpc: Tpc| weights[pitch_class(tpc) as usize] > 0.0;
    let mut defining = chord.members().enumerate().filter(|&(i, _)| i != 2).map(|(_, m)| m);
    if total <= 0.0 || !defining.all(sounds) {
        return false;
    }
    let best = chords_on(spelled).map(|c| fit(set_of(c), weights)).fold(f64::NEG_INFINITY, f64::max);
    fit(set_of(chord), weights) / total >= best / total - tolerance - 1e-9
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    fn window(names: &[&str]) -> Window {
        let spelled: Vec<Tpc> = names.iter().map(|name| tpc_from_name(name).unwrap()).collect();
        let mut weights = [0.0; 12];
        for &tpc in &spelled {
            weights[pitch_class(tpc) as usize] += 1.0;
        }
        (weights, spelled)
    }

    fn chord(root: &str, quality: Quality) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    #[test]
    fn a_triad_whose_notes_all_sound_has_evidence() {
        assert!(fits_nearly_best(chord("G", Quality::Major), &window(&["G", "B", "D"])));
    }

    #[test]
    fn a_seventh_chord_whose_seventh_is_silent_has_none() {
        assert!(!fits_nearly_best(chord("G", Quality::DominantSeventh), &window(&["G", "B", "D"])));
    }

    #[test]
    fn a_chord_without_its_root_has_none() {
        assert!(!fits_nearly_best(chord("E", Quality::Minor), &window(&["G", "B", "D"])));
    }

    #[test]
    fn a_slice_of_a_major_third_states_no_chord() {
        assert!(!settles(chord("Eb", Quality::Major), &window(&["Eb", "G"])));
    }

    #[test]
    fn a_slice_of_a_whole_triad_states_it() {
        assert!(settles(chord("Eb", Quality::Major), &window(&["Eb", "G", "Bb"])));
    }

    fn classes(names: &[&str]) -> PcSet {
        names.iter().fold(0, |set, name| set | 1 << pitch_class(tpc_from_name(name).unwrap()))
    }

    #[test]
    fn a_diminished_triad_without_its_fifth_is_not_identified() {
        assert!(!identifying_members_sound(chord("E", Quality::Diminished), classes(&["E", "G"])));
    }

    #[test]
    fn a_minor_triad_without_its_fifth_is_identified() {
        assert!(identifying_members_sound(chord("E", Quality::Minor), classes(&["E", "G"])));
    }

    #[test]
    fn an_augmented_triad_without_its_fifth_is_not_identified() {
        assert!(!identifying_members_sound(chord("Eb", Quality::Augmented), classes(&["Eb", "G"])));
    }

    #[test]
    fn a_seventh_chord_without_its_seventh_is_not_identified() {
        assert!(!identifying_members_sound(chord("G", Quality::DominantSeventh), classes(&["G", "B", "D"])));
    }
}
