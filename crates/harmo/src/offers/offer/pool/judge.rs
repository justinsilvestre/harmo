//! What the notes heard and the keys in play say of each reading of the moment that the hypotheses of a pool give.

use super::reasons::{LeftOut, Offered, Outcome, telling};
use super::{Basses, key_in_play, tonic_pedal};
use crate::engine::decision::fails;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::trace;
use crate::heard::Heard;
use crate::offers::evidence::notes::{BassHeard, Lacking, MomentNotes};
use crate::offers::offer::common_chord::named_in;
use crate::rules::chord::condition::stray::{Stray, Why, stray_note, unresolved_notes};
use crate::rules::chord::let_go::{self, LetGo};
use crate::rules::chord::sounding;
use crate::score::slicing::SliceNote;
use crate::theory::chord::Chord;
use crate::theory::diatonic::is_diatonic;
use crate::theory::label::Label;
use std::rc::Rc;

/// A reading a history of the pool gives the moment, with the spans of its chord there, from where it began to
/// where it ended, each with the members heard in it and, where the pool has futures, whether its key is in
/// play on a future along which it ends there.
pub struct Reading {
    pub hypothesis: KeyHypothesisId,
    pub label: Label,
    pub spans: Vec<Span>,
    /// Whether its chord is heard above a tonic pedal.
    pub is_over_pedal: bool,
    /// For a triad that a seventh chord of the history goes on as (`triads_gone_on_as`), what that chord let go of.
    pub goes_on_from: Option<LetGo>,
}

/// A reading with what became of it over each of its spans, in their order.
pub struct Judged {
    pub reading: Reading,
    pub outcomes: Vec<Outcome>,
    /// While a trace is recorded, each test that no span passes (`tests_failed`).
    pub failed: Vec<LeftOut>,
}

#[derive(Clone, Copy)]
pub struct Span {
    pub start: usize,
    /// The latest slice at which a history that came to the state began the chord (`Futures::latest_start`).
    pub latest_start: usize,
    pub end: usize,
    pub members: u8,
    pub key_in_play: Option<bool>,
}

impl Judged {
    /// The spans of its chord over which the reading is offered.
    pub fn spans_offered(&self) -> impl Iterator<Item = &Span> {
        self.reading
            .spans
            .iter()
            .zip(&self.outcomes)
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
    let let_go = let_go(heard, &entries);
    let triads = triads_gone_on_as(heard, &entries, &let_go);
    entries.extend(triads);
    let mut found: FastHashMap<(usize, usize, Label), Result<BassHeard, Lacking>> = FastHashMap::default();
    let mut bear_out = |reading: &Reading, span: &Span| {
        let (label, over) = (reading.label, (span.start, span.end));
        let borne =
            found.entry((over.0, over.1, label)).or_insert_with(|| notes.bear_out_over(heard, &label, over));
        if let Err(lacking) = *borne {
            fails(true, || LeftOut::NotBorneOut { lacking, over })?;
        }
        if let Some(let_go) = reading.goes_on_from {
            return Ok(Offered::GoesOnAs(let_go));
        }
        let bass = if reading.is_over_pedal { Ok(BassHeard::TonicPedal) } else { *borne };
        Ok(Offered::BorneOut { bass: bass.unwrap_or(BassHeard::AtMoment), over })
    };
    let key_heard = |reading: &Reading, span: &Span| {
        fails(!is_key_in_play(heard, reading, span), || LeftOut::KeyNotInPlay)
    };
    let has_let_go = |let_go: Option<LetGo>| let_go.map_or(Ok(()), |go| fails(true, || LeftOut::LetGo(go)));
    let mut of_span = |reading: &Reading, (span, let_go): (&Span, Option<LetGo>)| {
        key_heard(reading, span)?;
        let offered = bear_out(reading, span)?;
        has_let_go(let_go).map(|()| offered)
    };
    let let_go_of =
        |index: usize| let_go.get(index).into_iter().flatten().copied().chain(std::iter::repeat(None));
    let borne: Vec<Vec<Outcome>> = entries
        .iter()
        .enumerate()
        .map(|(index, r)| r.spans.iter().zip(let_go_of(index)).map(|span| of_span(r, span)).collect())
        .collect();
    let mut strays = strays(heard, &entries);
    let unresolved = unresolved(heard, &entries);
    add_harmonies_outside(heard, (&entries, &unresolved), &kept_out(&borne, &strays), &mut strays);
    let unstrayed = kept_out(&borne, &strays);
    let strays_tell = unstrayed.iter().any(|outcomes| any_stands(outcomes));
    let (named, mut outcomes) = match strays_tell {
        true => (named_in_keys_held(heard, &entries, &unstrayed), unstrayed),
        false => (Vec::new(), borne),
    };
    let figure_notes = over_figure_notes(heard, &entries, &outcomes);
    let before = trace::is_on().then(|| outcomes.clone());
    leave_out_over(&figure_notes, &mut outcomes);
    if outcomes.iter().any(|outcomes| any_stands(outcomes)) {
        offer_left_open((heard, &notes), (&entries, &unresolved), &strays, &mut outcomes);
    } else {
        let in_play =
            |outcome: &&mut Outcome| !matches!(outcome, Err(LeftOut::KeyNotInPlay | LeftOut::LetGo(_)));
        outcomes.iter_mut().flatten().filter(in_play).for_each(|out| *out = Ok(Offered::NoneBorneOut));
    }
    let mut failed: Vec<Vec<LeftOut>> = vec![Vec::new(); entries.len()];
    if let Some(before) = before {
        for (index, ((failed, reading), strays)) in failed.iter_mut().zip(&entries).zip(&strays).enumerate() {
            let figure_note = match any_stands(&before[index]) {
                true => figure_notes[index],
                false => figure_note_if_it_stood(heard, &entries, &before, index),
            };
            let strays = if strays_tell { &strays[..] } else { &[None] };
            *failed = tests_failed([
                &mut reading.spans.iter().map(|span| key_heard(reading, span).err()),
                &mut reading.spans.iter().map(|span| bear_out(reading, span).err()),
                &mut reading.spans.iter().zip(let_go_of(index)).map(|(_, let_go)| has_let_go(let_go).err()),
                &mut strays.iter().map(|stray| stray.map(LeftOut::KeptOut)),
                &mut std::iter::once(figure_note.map(LeftOut::KeptOut)),
            ]);
        }
    }
    let judged = entries.into_iter().zip(outcomes).zip(failed);
    let judged = judged.map(|((reading, outcomes), failed)| Judged { reading, outcomes, failed });
    judged.chain(named).collect()
}

/// Returns, for each test, given what it finds over each span of a reading, why the reading fails it, where every span does.
fn tests_failed(tests: [&mut dyn Iterator<Item = Option<LeftOut>>; LeftOut::TESTS + 1]) -> Vec<LeftOut> {
    let failed = |test: &mut dyn Iterator<Item = Option<LeftOut>>| {
        test.collect::<Option<Vec<LeftOut>>>()?.first().copied()
    };
    tests.into_iter().filter_map(failed).collect()
}

/// Returns what the seventh chord of each reading has let go of at the moment (`rules::chord::let_go`), for each of its spans.
fn let_go(heard: &Heard, entries: &[Reading]) -> Vec<Vec<Option<LetGo>>> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: FastHashMap<(usize, usize, Label), Option<LetGo>> = FastHashMap::default();
    let mut of_span = |label: Label, span: &Span| {
        let over = (span.start, span.end);
        let found = found.entry((over.0, over.1, label));
        *found.or_insert_with(|| let_go::let_go(slices, over, heard.now(), &label))
    };
    entries.iter().map(|entry| entry.spans.iter().map(|span| of_span(entry.label, span)).collect()).collect()
}

/// Returns the triads that the seventh chords of the readings go on as (`let_go::goes_on_as`), each over the spans in which its
/// chord has let go of the same member. `let_go` says what each has let go of over each span.
fn triads_gone_on_as(heard: &Heard, entries: &[Reading], let_go: &[Vec<Option<LetGo>>]) -> Vec<Reading> {
    let slice = &heard.slices()[heard.now()];
    let mut triads: Vec<Reading> = Vec::new();
    for (entry, let_go) in entries.iter().zip(let_go) {
        let first = triads.len();
        for (span, let_go) in entry.spans.iter().zip(let_go) {
            let Some(let_go) = let_go else { continue };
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

/// Returns, for each span of each reading, the note sounding at the moment that keeps its chord from being offered there,
/// if any (`stray_note`).
fn strays(heard: &Heard, entries: &[Reading]) -> Vec<Vec<Option<Stray>>> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: FastHashMap<(usize, usize, Chord), Option<Stray>> = FastHashMap::default();
    let mut stray = |label: Label, span: &Span| {
        let (chord, start, end) = (label.chord(), span.latest_start, span.end);
        *found
            .entry((start, end, chord))
            .or_insert_with(|| stray_note(slices, chord, (start, end), heard.now()))
    };
    entries.iter().map(|entry| entry.spans.iter().map(|span| stray(entry.label, span)).collect()).collect()
}

/// Returns the outcome of each span of each reading where a note that keeps its chord from the moment (`strays`) leaves it out.
fn kept_out(outcomes: &[Vec<Outcome>], strays: &[Vec<Option<Stray>>]) -> Vec<Vec<Outcome>> {
    let of_span = |(outcome, stray): (&Outcome, &Option<Stray>)| {
        let offered = (*outcome)?;
        stray.map_or(Ok(()), |stray| fails(true, || LeftOut::KeptOut(stray)))?;
        Ok(offered)
    };
    let of_reading = |(outcomes, strays): (&Vec<Outcome>, &Vec<Option<Stray>>)| {
        outcomes.iter().zip(strays).map(of_span).collect()
    };
    outcomes.iter().zip(strays).map(of_reading).collect()
}

fn any_stands(outcomes: &[Outcome]) -> bool {
    outcomes.iter().any(Outcome::is_ok)
}

/// Returns the readings in which the histories whose own chord a note keeps from the moment (`stray_note`) hear the chord
/// that the notes state there. `unstrayed` says which spans of each reading stand and which such a note keeps out. The key
/// heard does not rest on that one note, so the history goes on in its key, and what sounds is named in it:
/// the chord of a reading that stands, diatonic in the key, that holds every note sounding and whose root, third and any
/// seventh sound.
fn named_in_keys_held(heard: &Heard, entries: &[Reading], unstrayed: &[Vec<Outcome>]) -> Vec<Judged> {
    let standing: Vec<Label> = entries
        .iter()
        .zip(unstrayed)
        .filter(|(_, spans)| any_stands(spans))
        .map(|(entry, _)| entry.label)
        .collect();
    let sounding = &heard.slices()[heard.now()].notes;
    let mut stated: Vec<Label> = Vec::new();
    for label in standing.iter().filter(|label| sounding::state(sounding, label.chord())) {
        if !stated.contains(label) {
            stated.push(*label);
        }
    }
    let mut named: Vec<Judged> = Vec::new();
    for (entry, outcomes) in entries.iter().zip(unstrayed) {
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
    let span = Span { start: now, latest_start: now, end: now, members, key_in_play: None };
    Judged {
        reading: Reading { hypothesis, label, spans: vec![span], is_over_pedal: false, goes_on_from: None },
        outcomes: vec![Ok(Offered::InKeyHeld(stray))],
        failed: Vec::new(),
    }
}

/// Names each chord heard above a tonic pedal in root position: "inversions above the pedal point are not indicated" (Kostka,
/// Payne and Almén 2023, p. 210), since the search can only name such a chord over its lowest note above the pedal.
fn write_without_inversion_over_pedals(heard: &Heard, entries: &mut [Reading]) {
    let is_over_pedal = |entry: &Reading| {
        let is_under =
            |span: &Span| tonic_pedal::is_under(heard.slices(), (span.start, heard.now()), &entry.label);
        entry.spans.iter().any(is_under)
    };
    for entry in entries {
        entry.is_over_pedal = is_over_pedal(entry);
        if entry.is_over_pedal {
            entry.label.inversion = 0;
        }
    }
}

/// For each span of a reading, the notes sounding at the moment outside its chord that do not resolve within it
/// (`unresolved_notes`).
type Unresolved = Vec<Rc<[SliceNote]>>;

/// Returns the notes that each reading leaves unresolved.
fn unresolved(heard: &Heard, entries: &[Reading]) -> Vec<Unresolved> {
    let slices = &heard.slices()[..=heard.last()];
    let mut found: FastHashMap<(usize, Chord), Rc<[SliceNote]>> = FastHashMap::default();
    let mut notes = |chord: Chord, end: usize| {
        let notes = found.entry((end, chord));
        notes.or_insert_with(|| unresolved_notes(slices, chord, end, heard.now()).into()).clone()
    };
    let mut of_entry =
        |entry: &Reading| entry.spans.iter().map(|span| notes(entry.label.chord(), span.end)).collect();
    entries.iter().map(&mut of_entry).collect()
}

/// Adds to `strays` the readings whose chord leaves three or more pitches sounding outside it that do not resolve within it
/// (`unresolved`), where the notes state the chord of a reading that stands: "when three or more ornamental tones are
/// combined, there is a strong tendency to hear them as a harmony" (Temperley 2001, p. 161). `standing` says which spans of
/// each reading stand.
fn add_harmonies_outside(
    heard: &Heard,
    (entries, unresolved): (&[Reading], &[Unresolved]),
    standing: &[Vec<Outcome>],
    strays: &mut [Vec<Option<Stray>>],
) {
    let notes = &heard.slices()[heard.now()].notes;
    let is_stated = |(entry, spans): (&Reading, &Vec<Outcome>)| {
        any_stands(spans) && sounding::state(notes, entry.label.chord())
    };
    if !entries.iter().zip(standing).any(is_stated) {
        return;
    }
    for (stray, outside) in strays.iter_mut().flatten().zip(unresolved.iter().flatten()) {
        let note = sounding::harmony_of_their_own(outside);
        *stray = stray.or(note.map(|note| Stray { onset: heard.now(), note, why: Why::HarmonyOfTheirOwn }));
    }
}

/// Returns, for each reading that stands, the note that keeps it from the moment as an inversion that only a note of a
/// broken chord makes (`Basses::figure_note`; decision 53), where the same chord stands in the same key over the lowest bass it
/// has had. The other notes of a left hand's figure "are not part of the bass line, so we would not consider these notes to be
/// creating inversions at all" (Kostka, Payne and Almén 2023, p. 115). `standing` says which spans of each reading stand.
fn over_figure_notes(heard: &Heard, entries: &[Reading], standing: &[Vec<Outcome>]) -> Vec<Option<Stray>> {
    let began = |(entry, spans): (&Reading, &Vec<Outcome>)| {
        let spans = entry.spans.iter().zip(spans).filter(|(_, stands)| stands.is_ok());
        Some((entry.label, spans.map(|(span, _)| span.start).min()?))
    };
    let standing: Vec<(Label, usize)> = entries.iter().zip(standing).filter_map(began).collect();
    let mut basses: FastHashMap<Chord, Option<Basses>> = FastHashMap::default();
    let figure_note = |entry: &Reading| {
        let chord = entry.label.chord();
        let basses = basses.entry(chord).or_insert_with(|| basses_of(heard, chord, &standing));
        figure_note(entry.label, basses.as_ref()?, &standing)
    };
    entries.iter().map(figure_note).collect()
}

/// Returns the basses of a chord since the first of the readings that stand began it, or `None` where none of them has it.
fn basses_of(heard: &Heard, chord: Chord, standing: &[(Label, usize)]) -> Option<Basses> {
    let began = standing.iter().filter(|(label, _)| label.chord() == chord).map(|(_, start)| *start).min()?;
    Some(Basses::of(&heard.slices()[..=heard.last()], heard.now(), chord, began))
}

/// Returns the note that alone makes the inversion of a reading, where its chord stands in its key over the lowest of the
/// chord's basses.
fn figure_note(label: Label, basses: &Basses, standing: &[(Label, usize)]) -> Option<Stray> {
    let (onset, note) = basses.figure_note(label.bass())?;
    let is_led = |(other, _): &(Label, usize)| {
        other.key == label.key && other.chord() == label.chord() && basses.is_lowest(other.bass())
    };
    standing.iter().any(is_led).then_some(Stray { onset, note, why: Why::FigureNote })
}

/// Returns, for the trace, the note of a broken chord that would keep a reading out if the tests before it did not: that
/// which `over_figure_notes` finds where the reading stands beside those that do.
fn figure_note_if_it_stood(
    heard: &Heard,
    entries: &[Reading],
    outcomes: &[Vec<Outcome>],
    index: usize,
) -> Option<Stray> {
    let as_standing = |(place, outcomes): (usize, &Vec<Outcome>)| match place == index {
        true => vec![Ok(Offered::NoneBorneOut); outcomes.len()],
        false => outcomes.clone(),
    };
    let standing: Vec<Vec<Outcome>> = outcomes.iter().enumerate().map(as_standing).collect();
    over_figure_notes(heard, entries, &standing)[index]
}

/// Leaves out each reading that stands only over a note of a figure (`over_figure_notes`).
fn leave_out_over(figure_notes: &[Option<Stray>], outcomes: &mut [Vec<Outcome>]) {
    for (outcomes, note) in outcomes.iter_mut().zip(figure_notes) {
        let Some(note) = *note else { continue };
        let Err(why) = fails(true, || LeftOut::KeptOut(note)) else { continue };
        outcomes.iter_mut().filter(|outcome| outcome.is_ok()).for_each(|outcome| *outcome = Err(why));
    }
}

/// Offers each chord that the notes sounding at the moment leave open (`sounding::leave_open`), where every reading that stands leaves one of those notes outside its chord that does not
/// resolve within it (`unresolved`). Such readings do not account for the moment, so they do not tell against a chord that
/// holds all of its notes, though a member that identifies it is silent: there is "always a preference for considering
/// events as chord-tones rather than ornamental dissonances" (Temperley 2001, p. 153). Its key must be in play, its bass
/// heard, and no note keep it from the moment.
fn offer_left_open(
    (heard, notes): (&Heard, &MomentNotes),
    (entries, unresolved): (&[Reading], &[Unresolved]),
    strays: &[Vec<Option<Stray>>],
    outcomes: &mut [Vec<Outcome>],
) {
    let sounding = &heard.slices()[heard.now()].notes;
    let mut spans = outcomes.iter().flatten().zip(unresolved.iter().flatten());
    if spans.any(|(outcome, unresolved)| outcome.is_ok() && unresolved.is_empty()) {
        return;
    }
    let is_open = |entry: &Reading| sounding::leave_open(sounding, entry.label.chord(), entry.label.bass());
    let each = entries.iter().zip(strays).zip(outcomes).filter(|((entry, _), _)| is_open(entry));
    for ((entry, strays), outcomes) in each {
        for ((span, stray), outcome) in entry.spans.iter().zip(strays).zip(outcomes) {
            let is_out = matches!(outcome, Err(LeftOut::NotBorneOut { .. } | LeftOut::KeptOut(_)));
            if is_out && stray.is_none() && notes.is_bass_borne_out(heard, &entry.label, span.start) {
                *outcome = Ok(Offered::LeftOpen);
            }
        }
    }
}

/// Whether the key of a reading is in play by the report point, along the future on which `span` ends.
fn is_key_in_play(heard: &Heard, reading: &Reading, span: &Span) -> bool {
    span.key_in_play.unwrap_or_else(|| key_in_play::is_heard(heard, reading.hypothesis, reading.label.key))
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

    /// Judges the readings of a moment with a trace on, so that every test each fails is given.
    fn judged(heard: &Heard) -> Vec<Judged> {
        let Some((states, futures)) = states_at_moment(heard) else { return vec![] };
        trace::start(&[]);
        let judged = judge(heard, readings_along(heard, &states, &futures));
        trace::finish();
        judged
    }

    fn searched(fixture: &str) -> (Vec<Slice>, Analysis) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures").join(fixture);
        let slices = slice_score(&read_score(&path).unwrap());
        let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
        let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
        (slices, analysis)
    }

    /// Reports whether the switch let in another reading, which can keep out one that the reasons given of it alone did not.
    fn lets_in_another((before, after): (&[Judged], &[Judged]), index: usize) -> bool {
        let stands = |judged: &Judged| any_stands(&judged.outcomes);
        let newly_stands = |(before, after): (&Judged, &Judged)| stands(after) && !stands(before);
        before.iter().zip(after).enumerate().any(|(other, both)| other != index && newly_stands(both))
    }

    /// With the rule named switched off, each reading it left out is offered, or left out by another test it was said to fail.
    #[test]
    fn a_reading_left_out_would_be_offered_but_for_the_rules_named() {
        let mut rules_seen: Vec<&str> = Vec::new();
        for fixture in ["cadence.musicxml", "modulation.musicxml", "tonicization.musicxml"] {
            let (slices, analysis) = searched(fixture);
            for (at, lag) in (0..slices.len()).flat_map(|at| [(at, 2.0), (at, 8.0)]) {
                let heard = Heard::at(&analysis, &slices, at, lag);
                let all = judged(&heard);
                for (index, before) in all.iter().enumerate() {
                    let Some(Err(why)) = telling(&before.outcomes) else { continue };
                    let after = switch::without(why.rule(), || judged(&heard));
                    if !rules_seen.contains(&why.rule()) {
                        rules_seen.push(why.rule());
                    }
                    if let Some(Err(other)) = telling(&after[index].outcomes) {
                        let is_told = before.failed.iter().any(|failed| failed.rule() == other.rule())
                            || lets_in_another((&all, &after), index);
                        assert!(
                            is_told && other.rule() != why.rule(),
                            "{why:?} then {other:?} in {fixture}, slice {at}"
                        );
                    }
                }
            }
        }
        rules_seen.sort_unstable();
        assert_eq!(rules_seen, ["pool.kept_out.chord_not_suggested", "pool.let_go", "pool.not_borne_out"]);
    }
}
