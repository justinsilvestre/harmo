//! What the notes heard and the keys in play say of each reading of the moment that the hypotheses of a pool give.

use super::futures::InPlay;
use super::reasons::{LeftOut, Offered, Outcome, telling};
use super::{Basses, key_in_play, tonic_pedal};
use crate::engine::decision::fails;
use crate::engine::fast_hash::{FastHashMap, folded};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::evidence::notes::{BassHeard, Borne, MomentNotes, NotesFound, members_sounding};
use crate::offers::offer::common_chord::named_in;
use crate::rules::chord::condition::stray::{Stray, StrayBy, every_note_resolves, stray_note};
use crate::rules::chord::let_go::{self, LetGo};
use crate::rules::chord::sounding;
use crate::rules::grounds::HeardNote;
use crate::theory::chord::Chord;
use crate::theory::diatonic::is_diatonic;
use crate::theory::label::Label;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

/// A reading a history of the pool gives the moment, with the spans of its chord there, from where it began to
/// where it ended, each with the members heard in it and, where the pool has futures, whether its key is in
/// play on a future along which it ends there.
pub struct Reading {
    pub hypothesis: KeyHypothesisId,
    pub label: Label,
    pub spans: Vec<Span>,
    /// The notes by which its chord is heard above a tonic pedal, where it is.
    pub over_pedal: Option<NotesFound>,
    /// For a triad that a seventh chord of the history goes on as (`triads_gone_on_as`), what that chord let go of.
    pub goes_on_from: Option<LetGo>,
}

/// A reading with what became of it over each of its spans, in their order.
pub struct Judged {
    pub reading: Reading,
    /// The places of its spans in `cases`.
    places: Range<usize>,
    cases: Rc<Cases>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    /// The latest slice at which a history that came to the state began the chord (`Futures::starts`).
    pub latest_start: usize,
    pub end: usize,
    pub members: u8,
    pub key_in_play: Option<InPlay>,
}

impl Hash for Span {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key_in_play.hash(state);
        let slices = (self.start as u64) << 32 ^ (self.latest_start as u64) << 16 ^ self.end as u64;
        state.write_u64(folded(slices ^ u64::from(self.members) << 56));
    }
}

impl Judged {
    /// What became of the reading over each of its spans, in their order.
    pub fn outcomes(&self) -> impl Iterator<Item = &Outcome> {
        self.cases.of(self.places.clone()).map(|case| &self.cases.outcomes[case])
    }

    /// The spans of its chord over which the reading is offered.
    pub fn spans_offered(&self) -> impl Iterator<Item = &Span> {
        self.reading
            .spans
            .iter()
            .zip(self.outcomes())
            .filter(|(_, outcome)| outcome.is_ok())
            .map(|(span, _)| span)
    }

    /// What `OfferPool::extended` gives for the reading.
    pub fn extension(&self, heard: &Heard) -> (bool, bool) {
        let Reading { hypothesis, label, spans, .. } = &self.reading;
        let own = heard.segment_at(*hypothesis, heard.now()).map(|s| s.heard.start as usize);
        let is_longer = |span: &Span| own.is_some_and(|own| span.start < own);
        let notes = MomentNotes::of(heard);
        let is_borne_out = |own: usize, end: usize| notes.bear_out_over(heard, label, (own, end)).is_ok();
        let by_extension =
            |span: &Span| is_longer(span) && own.is_some_and(|own| !is_borne_out(own, span.end));
        (spans.iter().any(is_longer), self.spans_offered().any(by_extension))
    }
}

/// Judges each reading of the moment by the notes heard.
/// With futures, each state held at the moment's slice gives the readings it holds along its futures
/// (`readings_along`), and one is borne out where the notes bear it out over any span of its chord, from where
/// any history that left the state began it to where it ended on any future: the histories that leave one state
/// are one, and which of them the search stored decides nothing (principle 5, decision 31). Elsewhere each
/// history of the pool gives its own reading. Each faces the conditions any reading held faces.
/// Where the notes bear out no reading of the moment, they tell none apart, and none is left out by them.
/// Nor does a reading stand where a note sounding at the moment, struck under its chord and outside it, speaks for
/// another chord (`stray_note`), unless that would leave no reading that the notes bear out. Its history goes on, and
/// hears in its key the chord that the notes state there (`named_in_keys_held`). Where none that stands
/// accounts for the notes of the moment, the chords that those notes leave open stand beside them (`offer_left_open`).
/// Nor does a seventh chord stand that has let go of its root or seventh: its history names the triad it goes on as
/// (`triads_gone_on_as`).
/// Nor does an inversion stand that only a note of a broken chord makes (`over_figure_notes`).
/// A reading whose key is not in play by the report point is a common chord named before a sign that has not come
/// (`key_in_play`; decision 6), and is left out as well; with futures, the key must be in play
/// on a future along which the chord is borne out, not on another.
pub fn judge(heard: &Heard, mut entries: Vec<Reading>) -> Vec<Judged> {
    let notes = MomentNotes::of(heard);
    write_without_inversion_over_pedals(heard, &mut entries);
    let mut cases = Cases::default();
    cases.of_spans.reserve(entries.iter().map(|entry| entry.spans.len()).sum());
    cases.places.reserve(entries.len());
    cases.stretches.reserve(entries.len());
    entries.iter().for_each(|entry| cases.add(heard, entry));
    let mut let_go = let_go(heard, &cases);
    let triads = triads_gone_on_as(heard, &entries, (&cases, &let_go));
    triads.iter().for_each(|triad| cases.add(heard, triad));
    entries.extend(triads);
    let_go.resize(cases.each.len(), None);
    let mut found: Vec<Option<Borne>> = vec![None; cases.stretches.len()];
    let mut bear_out = |case: &Case, stretch: u32| {
        let over = (case.start, case.end);
        let borne = &mut found[stretch as usize];
        let (bass, notes) = match *borne.get_or_insert_with(|| notes.bear_out_over(heard, &case.label, over))
        {
            Ok(borne) => borne,
            Err(lacking) => {
                fails(true, || LeftOut::NotBorneOut { lacking, over })?;
                return Ok(Offered::NoneBorneOut);
            }
        };
        if let Some(let_go) = case.goes_on_from {
            return Ok(Offered::GoesOnAs(let_go, notes));
        }
        let (bass, notes) = case.over_pedal.map_or((bass, notes), |pedal| (BassHeard::TonicPedal, pedal));
        Ok(Offered::BorneOut { bass, over, notes })
    };
    let key_heard = |case: &Case| {
        let until = heard.last();
        let left_out = |in_play| fails(true, || LeftOut::KeyNotInPlay { in_play, until });
        case.key_in_play.or_else(left_out)
    };
    let has_let_go = |let_go: Option<LetGo>| let_go.map_or(Ok(()), |go| fails(true, || LeftOut::LetGo(go)));
    let mut of_case = |((case, &stretch), let_go): ((&Case, &u32), &Option<LetGo>)| {
        key_heard(case)?;
        let offered = bear_out(case, stretch)?;
        has_let_go(*let_go).map(|()| offered)
    };
    let borne: Vec<Outcome> =
        cases.each.iter().zip(&cases.stretch_of).zip(&let_go).map(&mut of_case).collect();
    let strays = strays(heard, &cases.each);
    let unstrayed = kept_out(&borne, &strays);
    let strays_tell = unstrayed.iter().any(Outcome::is_ok);
    let (named, mut outcomes) = match strays_tell {
        true => (named_in_keys_held(heard, &entries, (&cases, &unstrayed)), unstrayed),
        false => (Vec::new(), borne),
    };
    leave_out_over_figure_notes(heard, &cases.each, &mut outcomes);
    if outcomes.iter().any(Outcome::is_ok) {
        offer_left_open((heard, &notes), &cases.each, &strays, &mut outcomes);
    } else {
        let in_play = |outcome: &&mut Outcome| {
            !matches!(outcome, Err(LeftOut::KeyNotInPlay { .. } | LeftOut::LetGo(_)))
        };
        outcomes.iter_mut().filter(in_play).for_each(|out| *out = Ok(Offered::NoneBorneOut));
    }
    cases.outcomes = outcomes;
    let cases = Rc::new(cases);
    let mut first = 0;
    let judged = entries.into_iter().map(|reading| {
        let places = first..first + reading.spans.len();
        first = places.end;
        Judged { reading, places, cases: Rc::clone(&cases) }
    });
    judged.chain(named).collect()
}

/// All that decides what becomes of a reading over one span of its chord, whichever hypothesis gives it. Most hypotheses of a
/// moment share theirs with others.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Case {
    label: Label,
    start: usize,
    latest_start: usize,
    end: usize,
    key_in_play: InPlay,
    over_pedal: Option<NotesFound>,
    goes_on_from: Option<LetGo>,
}

impl Hash for Case {
    /// The rest seldom tells two cases apart that these don't.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.label.hash(state);
        let span = (self.start as u64) << 32 ^ (self.latest_start as u64) << 16 ^ self.end as u64;
        state.write_u64(folded(span));
    }
}

/// The cases of the readings of a moment, each judged once.
#[derive(Default)]
struct Cases {
    each: Vec<Case>,
    places: FastHashMap<Case, u32>,
    /// The stretches of music over which the cases hear their labels, from `start` to `end`, each with its number. Cases that
    /// differ otherwise may share one, and what depends only on it is found once.
    stretches: FastHashMap<(usize, usize, Label), u32>,
    /// The number of the stretch of each case in `each`.
    stretch_of: Vec<u32>,
    /// The place in `each` of the case of each span of each reading, the spans of one reading after those of the one before.
    of_spans: Vec<u32>,
    /// The place in `of_spans` of the first span of the reading added last.
    last_added: usize,
    /// What became of each, once judged.
    outcomes: Vec<Outcome>,
}

impl Cases {
    /// Adds the cases of a reading's spans.
    fn add(&mut self, heard: &Heard, reading: &Reading) {
        let first = self.of_spans.len();
        let before = std::mem::replace(&mut self.last_added, first);
        for (at, span) in reading.spans.iter().enumerate() {
            let case = Case {
                label: reading.label,
                start: span.start,
                latest_start: span.latest_start,
                end: span.end,
                key_in_play: key_in_play(heard, reading, span),
                over_pedal: reading.over_pedal,
                goes_on_from: reading.goes_on_from,
            };
            // Most readings share their cases with the one before, in the same order.
            let same = self.of_spans[..first].get(before + at).copied();
            if let Some(same) = same.filter(|&same| self.each[same as usize] == case) {
                self.of_spans.push(same);
                continue;
            }
            let place = *self.places.entry(case).or_insert_with(|| {
                let next = self.stretches.len() as u32;
                let stretch = self.stretches.entry((case.start, case.end, case.label));
                self.stretch_of.push(*stretch.or_insert(next));
                self.each.push(case);
                self.each.len() as u32 - 1
            });
            self.of_spans.push(place);
        }
    }

    /// The places in `each` of the cases of the spans at the places given.
    fn of(&self, spans: Range<usize>) -> impl Iterator<Item = usize> + '_ {
        self.of_spans[spans].iter().map(|&case| case as usize)
    }

    /// For each reading, in the order they were added, the places of its cases in `each`.
    fn of_each<'a>(&'a self, readings: &'a [Reading]) -> impl Iterator<Item = &'a [u32]> {
        let mut rest = &self.of_spans[..];
        readings.iter().map(move |reading| {
            let (own, others) = rest.split_at(reading.spans.len());
            rest = others;
            own
        })
    }
}

/// Returns what the seventh chord of each case has let go of at the moment (`rules::chord::let_go`).
fn let_go(heard: &Heard, cases: &Cases) -> Vec<Option<LetGo>> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: Vec<Option<Option<LetGo>>> = vec![None; cases.stretches.len()];
    let of_case = |(case, &stretch): (&Case, &u32)| {
        let over = (case.start, case.end);
        let find = || let_go::let_go(slices, over, heard.now(), &case.label);
        *found[stretch as usize].get_or_insert_with(find)
    };
    cases.each.iter().zip(&cases.stretch_of).map(of_case).collect()
}

/// Returns the triads that the seventh chords of the readings go on as (`let_go::goes_on_as`), each over the spans in which its
/// chord has let go of the same member. `let_go` says what the chord of each case has let go of.
fn triads_gone_on_as(
    heard: &Heard,
    entries: &[Reading],
    (cases, let_go): (&Cases, &[Option<LetGo>]),
) -> Vec<Reading> {
    let slice = &heard.slices()[heard.now()];
    let mut triads: Vec<Reading> = Vec::new();
    if let_go.iter().all(Option::is_none) {
        return triads;
    }
    for (entry, places) in entries.iter().zip(cases.of_each(entries)) {
        let first = triads.len();
        for (span, &case) in entry.spans.iter().zip(places) {
            let Some(let_go) = &let_go[case as usize] else { continue };
            let Some(label) = let_go::goes_on_as(&entry.label, let_go, slice) else { continue };
            // The triad above a root let go of has the seventh chord's third as its root.
            let members = if let_go.root.is_some() { span.members >> 1 } else { span.members & 0b111 };
            let span = Span { members, ..*span };
            match triads[first..].iter_mut().find(|triad| triad.label == label) {
                Some(triad) => triad.spans.push(span),
                None => {
                    triads.push(Reading { label, spans: vec![span], goes_on_from: Some(*let_go), ..*entry })
                }
            }
        }
    }
    triads
}

/// Returns, for each case, the note sounding at the moment that keeps its chord from being offered there, if any (`stray_note`).
fn strays(heard: &Heard, cases: &[Case]) -> Vec<Option<Stray>> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: FastHashMap<(usize, usize, Chord), Option<Stray>> = FastHashMap::default();
    let stray = |case: &Case| {
        let (chord, start, end) = (case.label.chord(), case.latest_start, case.end);
        *found
            .entry((start, end, chord))
            .or_insert_with(|| stray_note(slices, chord, (start, end), heard.now()))
    };
    cases.iter().map(stray).collect()
}

/// Returns the outcome of each case where a note that keeps its chord from the moment (`strays`) leaves it out.
fn kept_out(outcomes: &[Outcome], strays: &[Option<Stray>]) -> Vec<Outcome> {
    let of_case = |(outcome, stray): (&Outcome, &Option<Stray>)| {
        let offered = (*outcome)?;
        stray.map_or(Ok(()), |stray| fails(true, || LeftOut::KeptOut(stray)))?;
        Ok(offered)
    };
    outcomes.iter().zip(strays).map(of_case).collect()
}

/// Returns the readings in which the histories whose own chord a note keeps from the moment (`stray_note`) hear the chord
/// that the notes state there. `unstrayed` says which cases stand and which such a note keeps out. The key
/// heard does not rest on that one note, so the history goes on in its key, and what sounds is named in it:
/// the chord of a reading that stands, diatonic in the key, that holds every note sounding and whose root, third and any
/// seventh sound.
fn named_in_keys_held(
    heard: &Heard,
    entries: &[Reading],
    (cases, unstrayed): (&Cases, &[Outcome]),
) -> Vec<Judged> {
    // The cases come in the order of the readings, so the labels do too.
    let mut standing: Vec<Label> = Vec::new();
    for (case, _) in cases.each.iter().zip(unstrayed).filter(|(_, outcome)| outcome.is_ok()) {
        if !standing.contains(&case.label) {
            standing.push(case.label);
        }
    }
    let sounding = &heard.slices()[heard.now()].notes;
    let stated: Vec<Label> =
        standing.iter().filter(|label| sounding::state(sounding, label.chord())).copied().collect();
    let mut named: Vec<Judged> = Vec::new();
    if stated.is_empty() {
        return named;
    }
    for (entry, places) in entries.iter().zip(cases.of_each(entries)) {
        let outcomes = places.iter().map(|&case| &unstrayed[case as usize]);
        let Some(Err(LeftOut::KeptOut(stray))) = telling(outcomes) else { continue };
        let key = entry.label.key;
        for label in stated.iter().filter(|label| is_diatonic(label.chord(), key)) {
            let label = named_in(label, key);
            let is_named =
                |other: &Judged| (other.reading.hypothesis, other.reading.label) == (entry.hypothesis, label);
            if !standing.contains(&label) && !named.iter().any(is_named) {
                named.push(named_at_moment(heard, (entry.hypothesis, label), stray));
            }
        }
    }
    named
}

/// Returns a reading that names the notes of the moment in the key of a history whose own chord `stray` keeps out.
fn named_at_moment(heard: &Heard, (hypothesis, label): (KeyHypothesisId, Label), stray: Stray) -> Judged {
    let now = heard.now();
    let sounding = heard.slices()[now].notes.iter();
    let members = sounding.filter_map(|note| label.chord().member_index_enharmonic(note.tpc));
    let members = members.fold(0u8, |set, member| set | 1 << member);
    let notes = members_sounding(heard.slices(), (now, now), label.chord());
    let span = Span { start: now, latest_start: now, end: now, members, key_in_play: None };
    Judged {
        reading: Reading { hypothesis, label, spans: vec![span], over_pedal: None, goes_on_from: None },
        places: 0..1,
        cases: Rc::new(Cases {
            of_spans: vec![0],
            outcomes: vec![Ok(Offered::InKeyHeld(stray, notes))],
            ..Cases::default()
        }),
    }
}

/// Names each chord heard above a tonic pedal in root position: "inversions above the pedal point are not indicated" (Kostka,
/// Payne and Almén 2023, p. 210), since the search can only name such a chord over its lowest note above the pedal.
fn write_without_inversion_over_pedals(heard: &Heard, entries: &mut [Reading]) {
    let over_pedal = |entry: &Reading| {
        if !tonic_pedal::may_be_under(heard.slices(), heard.now(), &entry.label) {
            return None;
        }
        let under = |span: &Span| {
            tonic_pedal::under(heard.slices(), (span.start, heard.now(), span.end), &entry.label)
        };
        entry.spans.iter().find_map(under)
    };
    for entry in entries {
        entry.over_pedal = over_pedal(entry);
        if entry.over_pedal.is_some() {
            entry.label.inversion = 0;
        }
    }
}

/// Leaves out each reading that stands, as an inversion that only a note of a
/// broken chord makes (`Basses::figure_note`; decision 53), where the same chord stands in the same key over the lowest bass it
/// has had. The other notes of a left hand's figure "are not part of the bass line, so we would not consider these notes to be
/// creating inversions at all" (Kostka, Payne and Almén 2023, p. 115). `outcomes` says which cases stand.
fn leave_out_over_figure_notes(heard: &Heard, cases: &[Case], outcomes: &mut [Outcome]) {
    let stands = |(_, outcome): &(&Case, &Outcome)| outcome.is_ok();
    let standing = cases.iter().zip(&*outcomes).filter(stands).map(|(case, _)| (case.label, case.start));
    let standing: Vec<(Label, usize)> = standing.collect();
    let mut basses: FastHashMap<Chord, Option<Basses>> = FastHashMap::default();
    let mut notes: FastHashMap<Label, Option<Stray>> = FastHashMap::default();
    let slices = heard.slices();
    for (case, outcome) in cases.iter().zip(outcomes).filter(|(_, outcome)| outcome.is_ok()) {
        let label = case.label;
        let note = *notes.entry(label).or_insert_with(|| {
            let basses = basses.entry(label.chord());
            let basses = basses.or_insert_with(|| basses_of(heard, label.chord(), &standing));
            figure_note(label, basses.as_ref()?, &standing)
        });
        let Some(note) = note else { continue };
        let StrayBy::FigureNote { lowest } = note.by else { continue };
        // The bass that bears the reading out may be another note of the same name, below all those of the figure.
        let is_below = |bass: HeardNote| bass.note(slices).midi < lowest.note(slices).midi;
        if matches!(outcome, Ok(Offered::BorneOut { notes, .. }) if is_below(notes.bass)) {
            continue;
        }
        if let Err(why) = fails(true, || LeftOut::KeptOut(note)) {
            *outcome = Err(why);
        }
    }
}

/// Returns the basses of a chord since the first of the readings that stand began it, or `None` where none of them has it.
fn basses_of(heard: &Heard, chord: Chord, standing: &[(Label, usize)]) -> Option<Basses> {
    let began = standing.iter().filter(|(label, _)| label.chord() == chord).map(|(_, start)| *start).min()?;
    Some(Basses::of(&heard.slices()[..=heard.last()], heard.now(), chord, began))
}

/// Returns the note that alone makes the inversion of a reading, where its chord stands in its key over the lowest of the
/// chord's basses.
fn figure_note(label: Label, basses: &Basses, standing: &[(Label, usize)]) -> Option<Stray> {
    let (note, lowest) = basses.figure_note(label.bass())?;
    let is_led = |(other, _): &(Label, usize)| {
        other.key == label.key && other.chord() == label.chord() && basses.is_lowest(other.bass())
    };
    standing.iter().any(is_led).then_some(Stray { note, by: StrayBy::FigureNote { lowest } })
}

/// Offers each chord that the notes sounding at the moment leave open (`sounding::leave_open`), where every reading that stands leaves one of those notes outside its chord that does not
/// resolve within it (`every_note_resolves`). Such readings do not account for the moment, so they do not tell against a chord that
/// holds all of its notes, though a member that identifies it is silent: there is "always a preference for considering
/// events as chord-tones rather than ornamental dissonances" (Temperley 2001, p. 153). Its key must be in play, its bass
/// heard, and no note keep it from the moment.
fn offer_left_open(
    (heard, notes): (&Heard, &MomentNotes),
    cases: &[Case],
    strays: &[Option<Stray>],
    outcomes: &mut [Outcome],
) {
    let sounding = &heard.slices()[heard.now()].notes;
    let slices = &heard.slices()[..=heard.last()];
    let mut resolved: FastHashMap<(usize, Chord), bool> = FastHashMap::default();
    let mut leaves_none = |case: &Case| {
        let (end, chord) = (case.end, case.label.chord());
        let is_resolved = resolved.entry((end, chord));
        *is_resolved.or_insert_with(|| every_note_resolves(slices, chord, end, heard.now()))
    };
    // A dominant heard without its third has a silent member itself, so it doesn't tell against another chord that has one.
    let is_whole = |case: &Case, outcome: &Outcome| {
        outcome.is_ok_and(|offered| !offered.lacks_third(case.label.chord()))
    };
    if cases.iter().zip(&*outcomes).any(|(case, outcome)| is_whole(case, outcome) && leaves_none(case)) {
        return;
    }
    let is_open = |case: &Case| sounding::leave_open(sounding, case.label.chord(), case.label.bass());
    for ((case, stray), outcome) in cases.iter().zip(strays).zip(outcomes) {
        let is_out = matches!(outcome, Err(LeftOut::NotBorneOut { .. } | LeftOut::KeptOut(_)));
        if is_out
            && stray.is_none()
            && is_open(case)
            && let Some((bass, also)) = notes.bass_borne_out(heard, &case.label, case.start)
        {
            let members = members_sounding(heard.slices(), (heard.now(), heard.now()), case.label.chord());
            *outcome = Ok(Offered::LeftOpen(NotesFound { bass, members, also }));
        }
    }
}

/// Whether the key of a reading is in play by the report point, along the future on which `span` ends, or which are.
fn key_in_play(heard: &Heard, reading: &Reading, span: &Span) -> InPlay {
    span.key_in_play
        .unwrap_or_else(|| key_in_play::heard_in_play(heard, reading.hypothesis, reading.label.key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::decision::{Reason, switch};
    use crate::engine::ruleset::{Overrides, RuleSet};
    use crate::engine::search::{Analysis, analyze};
    use crate::offers::config::OfferConfig;
    use crate::offers::offer::pool::{readings_along, states_at_moment};
    use crate::rules::default_rules;
    use crate::score::musicxml::read_score;
    use crate::score::slicing::{Slice, slice_score};
    use std::path::Path;

    /// Judges the readings of a moment.
    fn judged(heard: &Heard) -> Vec<Judged> {
        let Some((states, futures)) = states_at_moment(heard) else { return vec![] };
        judge(heard, readings_along(heard, &states, &futures))
    }

    fn searched(fixture: &str) -> (Vec<Slice>, Analysis) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures").join(fixture);
        let slices = slice_score(&read_score(&path).unwrap());
        let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
        let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
        (slices, analysis)
    }

    /// With the rule named switched off, each reading it left out is offered, or left out by another rule.
    #[test]
    fn without_the_rule_named_a_reading_left_out_is_offered_or_left_out_by_another() {
        let mut rules_seen: Vec<&str> = Vec::new();
        for fixture in ["cadence.musicxml", "modulation.musicxml", "tonicization.musicxml"] {
            let (slices, analysis) = searched(fixture);
            for (at, lag) in (0..slices.len()).flat_map(|at| [(at, 2.0), (at, 8.0)]) {
                let heard = Heard::at(&analysis, &slices, at, lag);
                let all = judged(&heard);
                for (index, before) in all.iter().enumerate() {
                    let Some(Err(why)) = telling(before.outcomes()) else { continue };
                    let after = switch::without(why.rule(), || judged(&heard));
                    if !rules_seen.contains(&why.rule()) {
                        rules_seen.push(why.rule());
                    }
                    if let Some(Err(other)) = telling(after[index].outcomes()) {
                        assert_ne!(other.rule(), why.rule(), "{why:?} in {fixture}, slice {at}");
                    }
                }
            }
        }
        rules_seen.sort_unstable();
        assert_eq!(rules_seen, ["pool.kept_out.chord_not_suggested", "pool.let_go", "pool.not_borne_out"]);
    }
}
