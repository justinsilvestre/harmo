//! The evidence that the notes heard by the report point give for a chord or a key at a moment, from which
//! `offers::evidence` chooses the readings offered.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::offers::beat::{BEAT_LEVEL, end_after, unit};
use crate::offers::offer::pool::chord_bass::Basses;
use crate::offers::offer::pool::entering_bass::{entering, suspended};
use crate::offers::offer::pool::leading_bass::root_to_come;
use crate::offers::offer::pool::member_bass::{self, MemberBass};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::every_note_resolves;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use crate::theory::pitch_class_fit::{PcSet, PcWeights, fit};
use std::cell::RefCell;
use std::rc::Rc;

/// How far below the best-fitting chord a chord with evidence may fit the notes, per unit of sounding duration.
const FIT_TOLERANCE: f64 = 0.25;

/// How far after the moment, in quarter notes, the notes of a reading's segment count as evidence for its chord:
/// time for a suspension or appoggiatura on the beat to resolve, and the lag at which `analyze` and the viewer show
/// the readings offered.
const LOOK_AHEAD: f64 = 2.0;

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

/// What stands for the bass of a chord at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassHeard {
    /// Its bass is the bass heard, or a member of the chord heard below it since the chord began.
    AtMoment,
    /// The note that led the chord, though it no longer sounds (decision 52).
    LedChord,
    /// The bass struck on the strongest beat, though another note of its chord has been the bass since (decision 67).
    Leading,
    /// The low note from which a quick broken chord rises after a rest, struck between the beats (decision 72).
    UnderFigure,
    /// The root of a six-four, which comes into the bass after it (decision 68).
    ToCome,
    /// The note with which the bass line comes in after the chord's other notes (decision 73).
    Entering,
    /// The note to which one held over in the bass resolves (decision 73).
    Suspended,
    /// The lowest of the notes that stated the chord before a line went on alone (decision 55).
    UnderLine,
    /// None of its notes: a tonic pedal sounds below it (decision 54).
    TonicPedal,
}

/// The notes found that bear out a reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotesFound {
    /// The note heard as its bass, where it sounds or last sounded; for `BassHeard::TonicPedal`, the pedal.
    pub bass: HeardNote,
    /// The members that identify its chord.
    pub members: HeardNotes,
    /// The other notes that the way its bass is heard goes by:
    /// - for `BassHeard::AtMoment`, the lowest note at the moment, where that is no member of the chord and the bass is one
    ///   heard lowest at another slice: the last before it, or the lowest of its beat. The lowest notes of the slices between
    ///   are not given;
    /// - for `LedChord`, the bass where it was struck on the strongest beat, and where it lay lowest. It is compared with every lowest note since the
    ///   chord began or was last left, and each note outside the chord goes on to one of it, which are not given;
    /// - for `Leading` and `UnderFigure`, the lowest note at the moment. The bass is compared with every lowest note since the chord began or was
    ///   last left, which are not given;
    /// - for `ToCome`, the fifth where it was struck, and at the moment where it is held. The notes between it and the root
    ///   are not given;
    /// - for `UnderLine`, the line's note at the moment. The line is every note since `bass` last sounded, of which
    ///   those outside the chord go on to one of it;
    /// - for `TonicPedal`, the pedal before the chord began. It is the lowest note of every slice from there to `bass`.
    pub also: HeardNotes,
}

impl NotesFound {
    /// Reports whether these notes bear out a dominant seventh chord without its third (`is_heard_without_third`).
    pub fn lack_third(&self, chord: Chord) -> bool {
        let third = chord.members().nth(1).map(pitch_class);
        chord.quality == Quality::DominantSeventh
            && !self.members.iter().any(|note| Some(class_of(&note)) == third)
    }

    pub fn notes(&self) -> impl Iterator<Item = HeardNote> + '_ {
        [self.bass].into_iter().chain(self.members.iter()).chain(self.also.iter())
    }
}

/// What the notes heard lack to bear out a reading: the first thing asked for that they do not have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lacking {
    /// Its bass, `needed`, is not the bass heard: that is `heard`, unless nothing has sounded.
    Bass { needed: Tpc, heard: Option<HeardNote> },
    /// The members that identify its chord have not all sounded together with that bass. Those given are silent as long as the
    /// chord lasts.
    Members(Silent),
}

/// Over what bass the notes heard bear out a reading, with the notes, or what they lack for it.
pub type Borne = Result<(BassHeard, NotesFound), Lacking>;

/// The members that identify a chord and don't sound where they were looked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Silent([Option<Tpc>; 4]);

impl Silent {
    pub fn iter(&self) -> impl Iterator<Item = Tpc> + '_ {
        self.0.iter().flatten().copied()
    }
}

/// The notes of a moment: those of its slice and of its beat up to the report point, with the lowest notes since
/// the beat began.
pub struct MomentNotes {
    windows: [Window; 2],
    /// The first and last slice of each window: the moment's slice, and its beat up to the report point.
    spans: [(usize, usize); 2],
    /// The first and last slice of the beats in which the moment's notes sound, up to the report point: its own beat and any
    /// it is held into. The chord's bass may come in late, under notes already held, "the upper voices of a 5/3 chord whose
    /// bass is delayed" (Aldwell, Schachter and Cadwallader 2019, p. 355), so it is looked for in all of them.
    figure: (usize, usize),
    lowest: Vec<HeardNote>,
    /// Where nothing sounds from the beat's onset to the moment, the lowest note and the notes of the last slice
    /// before that sounded: what is heard through the rest.
    before_silence: Option<(HeardNote, Window)>,
    /// The last slice that sounded before the rest, where `before_silence` is.
    before_silence_at: Option<usize>,
    /// The basses of a chord held since a slice (`Basses::of`), as found so far.
    basses: RefCell<FastHashMap<(Chord, usize), Rc<Basses>>>,
    /// The pitch classes sounding from the moment back to each slice before it, and on to each after it, the nearest first, as far
    /// as they have been asked for (`MomentNotes::classes`).
    classes_around: RefCell<[Vec<PcSet>; 2]>,
}

impl MomentNotes {
    pub fn of(heard: &Heard) -> MomentNotes {
        let (slices, now) = (heard.slices(), heard.now());
        let so_far = &slices[..=heard.last()];
        let (onset, end) = unit(so_far, now, BEAT_LEVEL).window();
        let figure = (onset, end_after(so_far, now, BEAT_LEVEL) - 1);
        let lowest: Vec<HeardNote> = (onset..=now).filter_map(|i| HeardNote::lowest(slices, i)).collect();
        let last_sounding =
            (0..onset).rev().find(|&i| slices[i].bass().is_some()).filter(|_| lowest.is_empty());
        let before_silence = last_sounding
            .and_then(|i| HeardNote::lowest(slices, i).map(|note| (note, span_notes(slices, i, i))));
        let windows = [span_notes(slices, now, now), span_notes(slices, onset, end - 1)];
        let spans = [(now, now), (onset, end - 1)];
        let before_silence_at = last_sounding;
        let (basses, classes_around) = (RefCell::default(), RefCell::default());
        MomentNotes {
            windows,
            spans,
            figure,
            lowest,
            before_silence,
            before_silence_at,
            basses,
            classes_around,
        }
    }

    /// Reports whether the notes of the moment's slice state the reading's chord: its root, third and any seventh
    /// sound there spelled as the chord spells them, its bass is the lowest note sounding, and it fits the slice's
    /// notes better than any other chord on a note sounding there.
    /// Where another chord fits as well, as the major and the augmented triad fit E♭ and G alike, the slice leaves
    /// the chord unsettled among them rather than stating it (docs/design/listener-state.md, principle 2).
    pub fn states(&self, chord: Chord, bass: Tpc) -> bool {
        let slice = &self.windows[0];
        let is_spelled =
            chord.members().enumerate().filter(|&(i, _)| i != 2).all(|(_, m)| slice.1.contains(&m));
        self.lowest.last().map(class_of) == Some(pitch_class(bass)) && is_spelled && settles(chord, slice)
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

    /// Returns over what bass, and by which notes, the notes heard bear out a history's reading of the moment (`hypothesis`, reading `label`),
    /// or what they lack for it. They bear it out as they bear out a reading the listener holds there (docs/design/listener-state.md, "Which chord sounds"):
    /// its bass is the bass heard at the moment (`is_bass_heard`), or, where the lowest note is no member of its
    /// chord, the member of it last heard lowest since the chord began (`member_bass`; decision 21); and the members
    /// that identify its chord sound in the moment's slice, in its beat up to the report point, or over the span of
    /// the chord as that history heard it, from where the chord began to where it ended or the report point, since
    /// "some (or all) of the chord tones may appear in succession" (Burstein and Straus 2014, p. 125). Where the
    /// moment falls in a rest, from the beat's onset on, the notes of the last slice that sounded before it, with
    /// its lowest note as the bass, are what is heard there. The bass of an accompaniment figure over the chord, the
    /// member of it lowest in register among the notes sounding lowest in the moment's beat, is heard as its bass
    /// throughout the beat, and any beat into which the moment's notes are held (`member_bass::lowest_in_span`; decision 25), and so is the note that led a broken chord, while
    /// the chord lasts (`chord_bass`; decision 52), or that lay lowest in the chord under which a line goes on alone
    /// (decision 55). A reading that named the
    /// chord as it stood before its bass, third or seventh sounded names a reading that the notes have since
    /// sharpened past, and so has left play (principle 4). How well the chord fits the notes beside other chords decides nothing: which chord the notes
    /// identify is likelier is a tendency (Temperley 2001, p. 153).
    pub fn bear_out_past(
        &self,
        heard: &Heard,
        (hypothesis, end): (KeyHypothesisId, Option<usize>),
        label: &Label,
    ) -> Borne {
        let segment = heard.segment_at(hypothesis, heard.now());
        let own = segment.map(|segment| chord_span(heard, (hypothesis, end), &segment));
        let member = || member_bass::of(heard, hypothesis, *label);
        self.bear_out_within(heard, label, &member, own)
    }

    /// Returns what `bear_out_past` does for a history's reading of the moment, with the span of its chord given: where the chord began in that history, to where it ended on one of its futures or
    /// the report point (`offer::pool::futures`).
    pub fn bear_out_over(&self, heard: &Heard, label: &Label, own: (usize, usize)) -> Borne {
        let member = || member_bass::since(heard, *label, own);
        self.bear_out_within(heard, label, &member, Some(own))
    }

    fn bear_out_within(
        &self,
        heard: &Heard,
        label: &Label,
        member: &dyn Fn() -> Option<MemberBass>,
        own: Option<(usize, usize)>,
    ) -> Borne {
        let borne = self.bear_out_by_members(heard, label, member, own)?;
        if borne.1.lack_third(label.chord())
            && !own.is_some_and(|own| is_heard_as_dominant(heard, label, own))
        {
            return Err(Lacking::Members(Silent([label.chord().members().nth(1), None, None, None])));
        }
        Ok(borne)
    }

    fn bear_out_by_members(
        &self,
        heard: &Heard,
        label: &Label,
        member: &dyn Fn() -> Option<MemberBass>,
        own: Option<(usize, usize)>,
    ) -> Borne {
        let lacking = match self.bass_or_member_heard(heard, label, member) {
            None => Lacking::Bass { needed: label.bass(), heard: self.lowest_heard() },
            Some((bass, also)) => match self.members_near(heard, label.chord(), own) {
                Ok(members) => return Ok((BassHeard::AtMoment, NotesFound { bass, members, also })),
                Err(silent) => Lacking::Members(silent),
            },
        };
        own.and_then(|own| self.bass_still_heard(heard, label, own)).ok_or(lacking)
    }

    /// Returns the members that identify a chord where they sound in the moment's slice, its beat, the last slice before a rest,
    /// or the span of the chord, the first of these that has them all, or else the first that lacks only the third of a dominant
    /// seventh, or the third or fifth of a diminished seventh; or those silent in the last of them.
    fn members_near(
        &self,
        heard: &Heard,
        chord: Chord,
        own: Option<(usize, usize)>,
    ) -> Result<HeardNotes, Silent> {
        let slices = heard.slices();
        let before_silence = self.before_silence_at.map(|at| (at, at));
        let spans = [Some(self.spans[0]), Some(self.spans[1]), before_silence, own];
        // Most chords lack a member, which the pitch classes sounding tell without a search for the notes.
        let spans = spans.into_iter().flatten().map(|span| (span, self.classes(heard, span)));
        let whole = spans.clone().find(|&(_, classes)| identifying_members_sound(chord, classes));
        if let Some((span, _)) = whole {
            return identifying_members(slices, span, chord);
        }
        let may_lack_one = matches!(chord.quality, Quality::DominantSeventh | Quality::DiminishedSeventh);
        let without_one =
            || spans.clone().find_map(|(span, _)| identifying_members(slices, span, chord).ok());
        let silent = || {
            let classes = spans.clone().last().map_or(0, |(_, classes)| classes);
            let mut silent = [None; 4];
            let is_silent = |member: &Tpc| classes & 1 << pitch_class(*member) == 0;
            silent
                .iter_mut()
                .zip(identifying(chord))
                .for_each(|(place, member)| *place = Some(member).filter(is_silent));
            Silent(silent)
        };
        may_lack_one.then(without_one).flatten().ok_or_else(silent)
    }

    /// The pitch classes sounding from the first slice of a span to its last.
    fn classes(&self, heard: &Heard, (first, last): (usize, usize)) -> PcSet {
        let (slices, now) = (heard.slices(), heard.now());
        if !(first..=last).contains(&now) {
            return classes_of(slices, (first, last));
        }
        let [before, after] = &mut *self.classes_around.borrow_mut();
        let reach = |sets: &mut Vec<PcSet>, steps: usize, at: &dyn Fn(usize) -> usize| {
            for step in sets.len()..=steps {
                let so_far = sets.last().copied().unwrap_or(0);
                sets.push(so_far | classes_of(slices, (at(step), at(step))));
            }
            sets[steps]
        };
        reach(before, now - first, &|step| now - step) | reach(after, last - now, &|step| now + step)
    }

    /// Returns the note that bears out the bass of a reading whose chord began at slice `start` as `bear_out_past` asks, if one
    /// does: the bass heard at the moment, or a member of the chord that stands for it, with the lowest note at the moment where
    /// the member stands for that (`MemberBass::over`).
    pub fn bass_borne_out(
        &self,
        heard: &Heard,
        label: &Label,
        start: usize,
    ) -> Option<(HeardNote, HeardNotes)> {
        self.bass_or_member_heard(heard, label, &|| member_bass::since(heard, *label, (start, heard.now())))
    }

    fn bass_or_member_heard(
        &self,
        heard: &Heard,
        label: &Label,
        member: &dyn Fn() -> Option<MemberBass>,
    ) -> Option<(HeardNote, HeardNotes)> {
        let is_bass = |bass: &MemberBass| bass.member == label.bass();
        let lowest_member = || member_bass::lowest_in_span(heard, *label, self.figure).filter(is_bass);
        let member = || {
            member()
                .filter(is_bass)
                .or_else(lowest_member)
                .map(|bass| (bass.note, HeardNotes::found(bass.over.into_iter())))
        };
        self.bass_heard(heard, label).map(|note| (note, HeardNotes::default())).or_else(member)
    }

    /// Reports whether a reading's bass is the bass heard at the moment (`bass_heard`).
    pub fn is_bass_heard(&self, heard: &Heard, label: &Label) -> bool {
        self.bass_heard(heard, label).is_some()
    }

    /// Returns the bass heard at the moment that is a reading's bass, if one is: the lowest note sounding, or, in a rest,
    /// the lowest note of the last slice that sounded, or the bass remembered below the notes sounding
    /// (`memory.bass`).
    fn bass_heard(&self, heard: &Heard, label: &Label) -> Option<HeardNote> {
        let is_bass = |note: &HeardNote| class_of(note) == pitch_class(label.bass());
        let remembered = heard.bass_memory(heard.now()).and_then(|memory| memory.remembered);
        let remembered = || HeardNote::lowest(heard.slices(), remembered?.slice as usize).filter(is_bass);
        self.lowest_heard().filter(is_bass).or_else(remembered)
    }

    /// The lowest note sounding, or, in a rest, that of the last slice that sounded.
    fn lowest_heard(&self) -> Option<HeardNote> {
        self.lowest.last().copied().or(self.before_silence.as_ref().map(|(lowest, _)| *lowest))
    }

    /// Reports whether the notes of the moment itself support the reading's chord: its bass is the lowest note
    /// sounding at the moment, and it fits the notes of the moment's slice or beat nearly as well as any chord.
    /// For diagnosis.
    pub fn supports_at_moment(&self, label: &Label) -> bool {
        self.lowest.last().map(class_of) == Some(pitch_class(label.bass()))
            && self.windows.iter().any(|window| fits_nearly_best(label.chord(), window))
    }

    /// Returns how the chord of a reading, held from slice `start` to `end`, is heard over its bass though that does not sound
    /// lowest at the moment, if it is: under a line that goes on alone, as the chord that its bass led (`chord_bass`,
    /// `leading_bass`), or as a six-four whose root comes after it (`leading_bass`).
    fn bass_still_heard(
        &self,
        heard: &Heard,
        label: &Label,
        (start, end): (usize, usize),
    ) -> Option<(BassHeard, NotesFound)> {
        let (slices, now) = (&heard.slices()[..=heard.last()], heard.now());
        let (chord, bass) = (label.chord(), label.bass());
        let basses = Rc::clone(
            (self.basses.borrow_mut().entry((chord, start)))
                .or_insert_with(|| Rc::new(Basses::of(slices, now, chord, start))),
        );
        let under_line = basses.heard_under_a_line(slices, now, chord, bass);
        let under_line = under_line.map(|notes| (BassHeard::UnderLine, notes));
        let led = || basses.still_heard(slices, now, chord, bass).map(|notes| (BassHeard::LedChord, notes));
        let leads = || basses.led(slices, now, chord, bass);
        let to_come =
            || root_to_come(slices, (now, end), chord, bass).map(|notes| (BassHeard::ToCome, notes));
        let span = (start, now, end.min(slices.len() - 1));
        let entering = || entering(slices, span, chord, bass).map(|notes| (BassHeard::Entering, notes));
        let suspended = || suspended(slices, span, chord, bass).map(|notes| (BassHeard::Suspended, notes));
        under_line.or_else(led).or_else(leads).or_else(to_come).or_else(entering).or_else(suspended)
    }

    fn is_bass_lowest(&self, label: &Label) -> bool {
        self.lowest.iter().any(|note| class_of(note) == pitch_class(label.bass()))
    }
}

/// Reports whether a dominant seventh whose third is silent from slice `start` to slice `end`, where its chord lasts, is still heard as one
/// (decision 49 of docs/design/listener-state.md):
/// - It is the dominant of its own key. An applied dominant is known by its third: "the temporary leading tone, taken by itself,"
///   is what tonicizes (Aldwell, Schachter and Cadwallader 2019, p. 549).
/// - It leaves no note of the moment unresolved.
/// - It goes on to its tonic.
fn is_heard_as_dominant(heard: &Heard, label: &Label, (_, end): (usize, usize)) -> bool {
    let slices = &heard.slices()[..=heard.last()];
    is_own_dominant(label)
        && every_note_resolves(slices, label.chord(), end, heard.now())
        && goes_to_tonic(slices, label, end)
}

/// Reports whether a reading's chord stands on the fifth degree of its key, and isn't applied to another.
fn is_own_dominant(label: &Label) -> bool {
    let degree = (pitch_class(label.chord().root) + 12 - pitch_class(label.key.tonic)) % 12;
    label.tonicized.is_none() && degree == 7
}

/// Reports whether the music goes on from a dominant that lasts to slice `end` to the tonic of its key: the tonic and its third
/// sound in the beat, or what is left of it, in which the next chord begins. They do in I, in I⁶ and in the VI of a deceptive cadence.
fn goes_to_tonic(slices: &[Slice], label: &Label, end: usize) -> bool {
    let next = end + 1;
    if next >= slices.len() {
        return false;
    }
    let until = unit(slices, next, BEAT_LEVEL).window().1.max(next + 1);
    let classes = classes_of(slices, (next, until - 1));
    let tonic = pitch_class(label.key.tonic);
    let sounds = |above: u8| classes & 1 << ((tonic + above) % 12) != 0;
    sounds(0) && (sounds(3) || sounds(4))
}

/// Returns the note by which the bass that a reading names was last lowest from slice `start` to before slice `now`, if it was.
pub fn lowest_before(slices: &[Slice], needed: Tpc, (start, now): (usize, usize)) -> Option<HeardNote> {
    let lowest = (start..now).rev().filter_map(|at| HeardNote::lowest(slices, at));
    lowest.into_iter().find(|note| class_of(note) == pitch_class(needed))
}

/// Returns the last slice of a segment heard by the report point, at most `LOOK_AHEAD` after the moment.
fn segment_end(heard: &Heard, segment: &KeySegment, now: usize) -> usize {
    let slices = heard.slices();
    let start = segment.heard.start as usize;
    let end_time = (slices[start].start + segment.heard.duration).min(slices[now].start + LOOK_AHEAD);
    (now..=heard.last()).take_while(|&i| slices[i].start < end_time - 1e-9).last().unwrap_or(now)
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

pub fn set_of(chord: Chord) -> PcSet {
    chord.members().fold(0, |set, tpc| set | 1 << pitch_class(tpc))
}

/// Reports whether the members that identify a chord sound among `classes`: its root, third and any seventh, and
/// its fifth unless that is the perfect fifth, the one member that may be left out (Kostka, Payne and Almén 2023,
/// pp. 82, 121). An augmented triad without its raised fifth sounds as the major triad on its root, and a
/// diminished triad without its diminished fifth as the minor triad, so that E–G is no diminished triad on E.
pub fn identifying_members_sound(chord: Chord, classes: PcSet) -> bool {
    identifying(chord).all(|member| classes & 1 << pitch_class(member) != 0)
}

/// The members that identify a chord, as `identifying_members_sound` asks for them.
pub fn identifying(chord: Chord) -> impl Iterator<Item = Tpc> {
    let root = pitch_class(chord.root);
    let is_perfect_fifth = move |tpc: Tpc| (pitch_class(tpc) + 12 - root) % 12 == 7;
    chord
        .members()
        .enumerate()
        .filter(move |&(i, member)| i != 2 || !is_perfect_fifth(member))
        .map(|(_, m)| m)
}

/// Returns a note for each of the members that identify a chord, where it first sounds from the first to the last slice given;
/// or the members that don't sound there, if any.
pub fn identifying_members(
    slices: &[Slice],
    over: (usize, usize),
    chord: Chord,
) -> Result<HeardNotes, Silent> {
    identifying_members_among(slices, over, chord, |_| true)
}

/// Returns what `identifying_members` does, reading only the notes that `counts` accepts.
pub fn identifying_members_among(
    slices: &[Slice],
    over: (usize, usize),
    chord: Chord,
    counts: impl Fn(&SliceNote) -> bool,
) -> Result<HeardNotes, Silent> {
    let (first, last) = over;
    members_among(slices, over, chord, &counts).or_else(|(found, silent)| {
        let is_heard = |member| silent.iter().all(|other| other != member);
        if is_heard_incomplete(chord, is_heard) {
            return Ok(found);
        }
        let fifth = chord.members().nth(2).filter(|_| is_heard_without_third(chord, is_heard));
        let is_fifth = |note: &SliceNote| {
            counts(note) && fifth.is_some_and(|fifth| pitch_class(note.tpc) == pitch_class(fifth))
        };
        let note = (first..=last).find_map(|at| HeardNote::find(slices, at, is_fifth)).ok_or(silent)?;
        Ok(HeardNotes::found(found.iter().chain([note])))
    })
}

/// Returns a note for each of the members that identify a chord; or those found and the members silent, if any are.
fn members_among(
    slices: &[Slice],
    (first, last): (usize, usize),
    chord: Chord,
    counts: &dyn Fn(&SliceNote) -> bool,
) -> Result<HeardNotes, (HeardNotes, Silent)> {
    let (mut found, mut silent) = ([None; 4], [None; 4]);
    identifying(chord).zip(&mut silent).for_each(|(member, place)| *place = Some(member));
    for at in first..=last {
        for (place, note) in slices[at].notes.iter().enumerate().filter(|(_, note)| counts(note)) {
            let is_it = |member: &Option<Tpc>| member.map(pitch_class) == Some(pitch_class(note.tpc));
            if let Some(member) = silent.iter().position(is_it) {
                silent[member] = None;
                found[member] = Some(HeardNote::at(slices, (at, place)));
            }
        }
        if silent.iter().all(Option::is_none) {
            return Ok(HeardNotes::found(found.into_iter().flatten()));
        }
    }
    Err((HeardNotes::found(found.into_iter().flatten()), Silent(silent)))
}

/// Reports whether a chord may be heard though its third is silent, where `is_heard` says which of the members that identify it sound: a
/// dominant seventh whose root and seventh do, if its fifth sounds with them. "Neither root nor 7th can be omitted", but "examples with the 3rd omitted are not
/// rare" (Kostka, Payne and Almén 2023, p. 224).
pub fn is_heard_without_third(chord: Chord, is_heard: impl Fn(Tpc) -> bool) -> bool {
    let is_third = |member: Tpc| chord.members().nth(1) == Some(member);
    chord.quality == Quality::DominantSeventh
        && identifying(chord).all(|member| is_third(member) || is_heard(member))
}

/// Reports whether a diminished seventh chord is heard though its third or its fifth is silent, where `is_heard` says which of its
/// members sound: an incomplete seventh chord "must contain at least the root and the 7th" (Kostka, Payne and Almén 2023, p. 237), and
/// the third or the fifth sounds with them.
pub fn is_heard_incomplete(chord: Chord, is_heard: impl Fn(Tpc) -> bool) -> bool {
    let heard: Vec<bool> = chord.members().map(is_heard).collect();
    chord.quality == Quality::DiminishedSeventh && heard[0] && heard[3] && (heard[1] || heard[2])
}

/// Returns a note for each member of a chord that sounds from the first to the last slice given.
pub fn members_sounding(slices: &[Slice], (first, last): (usize, usize), chord: Chord) -> HeardNotes {
    let note = |member| HeardNote::first_of_class(slices, first..=last, member);
    HeardNotes::found(chord.members().filter_map(note))
}

fn class_of(note: &HeardNote) -> u8 {
    pitch_class(note.tpc())
}

/// The pitch classes sounding from slice `first` to slice `last`.
pub fn classes_of(slices: &[Slice], (first, last): (usize, usize)) -> PcSet {
    slices[first..=last]
        .iter()
        .flat_map(|slice| slice.notes.iter())
        .fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// Reports whether the notes that identify a chord all sound at once in some slice of its span.
pub fn sounds_together(slices: &[Slice], (first, last): (usize, usize), chord: Chord) -> bool {
    (first..=last).any(|at| identifying_members_sound(chord, classes_of(slices, (at, at))))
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
    use crate::engine::test_layers::slice_of;
    use crate::pitch::tpc_from_name;
    use crate::theory::key::Key;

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

    #[test]
    fn the_members_that_identify_a_chord_are_found_or_named_as_silent() {
        let slices = [slice_of(0.0, &[("G", 43), ("D", 62)]), slice_of(1.0, &[("B", 59)])];
        let seventh = chord("G", Quality::DominantSeventh);
        let found = identifying_members(&slices, (0, 1), chord("G", Quality::Major)).unwrap();
        let places: Vec<_> = found.iter().map(|note| (note.slice(), note.note(&slices).midi)).collect();
        assert_eq!(places, [(0, 43), (1, 59)]);
        let silent = identifying_members(&slices, (0, 1), seventh).unwrap_err();
        assert_eq!(silent.iter().collect::<Vec<_>>(), [tpc_from_name("F").unwrap()]);
    }

    #[test]
    fn a_dominant_seventh_is_found_by_its_fifth_where_its_third_is_silent() {
        let slices = [slice_of(0.0, &[("G", 43), ("F", 65)]), slice_of(1.0, &[("D", 62)])];
        let lacks_third = |quality| {
            let chord = chord("G", quality);
            let members = identifying_members(&slices, (0, 1), chord).ok()?;
            let bass = HeardNote::lowest(&slices, 0)?;
            Some(NotesFound { bass, members, also: HeardNotes::default() }.lack_third(chord))
        };
        assert_eq!(lacks_third(Quality::DominantSeventh), Some(true));
        assert_eq!(lacks_third(Quality::MinorSeventh), None);
        assert!(identifying_members(&slices[..1], (0, 0), chord("G", Quality::DominantSeventh)).is_err());
    }

    /// In m. 56 of the first movement of Mozart's K. 457, A, G♭ and E♭ sound without the C of the diminished seventh chord.
    #[test]
    fn a_diminished_seventh_may_lack_its_third_or_its_fifth() {
        let is_found = |notes: &[(&str, i32)], quality| {
            identifying_members(&[slice_of(0.0, notes)], (0, 0), chord("A", quality)).is_ok()
        };
        let (root, third, fifth, seventh) = (("A", 45), ("C", 60), ("Eb", 63), ("Gb", 66));
        assert!(is_found(&[root, fifth, seventh], Quality::DiminishedSeventh));
        assert!(is_found(&[root, third, seventh], Quality::DiminishedSeventh));
        assert!(!is_found(&[root, seventh], Quality::DiminishedSeventh));
        assert!(!is_found(&[third, fifth, seventh], Quality::DiminishedSeventh));
        assert!(!is_found(&[root, fifth, seventh], Quality::HalfDiminishedSeventh));
    }

    /// The seventh chord on the fourth degree of E minor has the notes of a dominant seventh, but is no dominant there.
    #[test]
    fn a_dominant_seventh_on_another_degree_is_not_the_dominant_of_its_key() {
        let on = |root: &str, tonic: &str| {
            let chord = chord(root, Quality::DominantSeventh);
            is_own_dominant(&Label::new(Key::parse(tonic, "minor").unwrap(), None, chord, chord.root))
        };
        assert!(on("A", "D"));
        assert!(!on("A", "E"));
    }

    #[test]
    fn a_dominant_goes_to_the_tonic_where_that_and_its_third_sound_next() {
        let dominant = slice_of(0.0, &[("G", 43), ("D", 62), ("F", 65)]);
        let goes = |next: &[(&str, i32)]| {
            let c = Key::parse("C", "major").unwrap();
            let label =
                Label::new(c, None, chord("G", Quality::DominantSeventh), tpc_from_name("G").unwrap());
            goes_to_tonic(&[dominant.clone(), slice_of(1.0, next)], &label, 0)
        };
        assert!(goes(&[("C", 48), ("E", 64)]));
        assert!(goes(&[("A", 45), ("C", 60), ("E", 64)]), "in a deceptive cadence");
        assert!(!goes(&[("C", 48), ("F", 65), ("A", 69)]));
    }
}
