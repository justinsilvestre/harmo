//! The hypotheses from which readings are offered for a moment.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::trace::BassHeard;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::{MomentNotes, chord_span, is_under_a_line};
use crate::offers::offer::common_chord::{PIVOT_WINDOW, named_in};
use crate::rules::chord::condition::stray::{Stray, Why, stray_note, unresolved_notes};
use crate::rules::chord::sounding;
use crate::score::slicing::SliceNote;
use crate::theory::chord::Chord;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;
use crate::theory::label::Label;
use chord_bass::Basses;
pub use futures::{ChordEnd, Futures};
use futures::{Link, Turns};
pub use shared::SharedPools;
use std::rc::Rc;
use std::sync::Arc;

pub mod chord_bass;
pub mod futures;
mod key_in_play;
pub mod member_bass;
mod shared;
pub mod tonic_pedal;

/// Whether diagnosis is on: `HARMO_OFFER_CLASSES` is set.
fn diagnosing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("HARMO_OFFER_CLASSES").is_some())
}

/// A reading a history of the pool gives the moment, with the spans of its chord there, from where it began to
/// where it ended, each with the members heard in it and, where the pool has futures, whether its key is in
/// play on a future along which it ends there.
struct Reading {
    hypothesis: KeyHypothesisId,
    label: Label,
    spans: Vec<Span>,
}

struct Span {
    start: usize,
    /// The latest slice at which a history that came to the state began the chord (`Futures::latest_start`).
    latest_start: usize,
    end: usize,
    members: u8,
    key_in_play: Option<bool>,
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

/// Returns which spans of each reading the notes bear out (`borne`) and no note keeps from the moment (`strays`).
fn without(borne: &[Vec<bool>], strays: &[Vec<Option<Stray>>]) -> Vec<Vec<bool>> {
    let spans = |(borne, strays): (&Vec<bool>, &Vec<Option<Stray>>)| {
        borne.iter().zip(strays).map(|(&borne, stray)| borne && stray.is_none()).collect()
    };
    borne.iter().zip(strays).map(spans).collect()
}

/// Returns the readings in which the histories whose own chord a note keeps from the moment (`stray_note`) hear the chord
/// that the notes state there, each with its hypothesis. `borne` says which spans of each reading the notes bear out, and
/// `unstrayed` which of those no such note rules out. The key heard does not rest on that one note, so the history goes on
/// in its key, and what sounds is named in it: the chord of a reading that stands, diatonic in the key, that holds every
/// note sounding and whose root, third and any seventh sound.
fn named_in_keys_held(
    heard: &Heard,
    entries: &[Reading],
    (borne, unstrayed): (&[Vec<bool>], &[Vec<bool>]),
) -> Vec<(KeyHypothesisId, Label)> {
    let is_any = |spans: &[bool]| spans.contains(&true);
    let standing: Vec<Label> = entries
        .iter()
        .zip(unstrayed)
        .filter(|(_, spans)| is_any(spans))
        .map(|(entry, _)| entry.label)
        .collect();
    let sounding = &heard.slices()[heard.now()].notes;
    let mut stated: Vec<Label> = Vec::new();
    for label in standing.iter().filter(|label| sounding::state(sounding, label.chord())) {
        if !stated.contains(label) {
            stated.push(*label);
        }
    }
    let mut named: Vec<(KeyHypothesisId, Label)> = Vec::new();
    for ((entry, borne), unstrayed) in entries.iter().zip(borne).zip(unstrayed) {
        if !is_any(borne) || is_any(unstrayed) {
            continue;
        }
        let key = entry.label.key;
        for label in stated.iter().filter(|label| is_diatonic(label.chord(), key)) {
            let reading = (entry.hypothesis, named_in(label, key));
            if !standing.contains(&reading.1) && !named.contains(&reading) {
                named.push(reading);
            }
        }
    }
    named
}

/// Returns what stands for the bass of a reading at the moment, for the trace.
fn bass_heard((heard, notes): (&Heard, &MomentNotes), entry: &Reading) -> BassHeard {
    let is_over_pedal =
        |span: &Span| tonic_pedal::is_under(heard.slices(), (span.start, heard.now()), &entry.label);
    if entry.spans.iter().any(is_over_pedal) {
        BassHeard::TonicPedal
    } else if entry.spans.iter().any(|span| notes.is_bass_borne_out(heard, &entry.label, span.start)) {
        BassHeard::AtMoment
    } else if entry.spans.iter().any(|span| is_under_a_line(heard, &entry.label, span.start)) {
        BassHeard::UnderLine
    } else {
        BassHeard::LedChord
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
    for entry in entries.iter_mut().filter(|entry| is_over_pedal(entry)) {
        entry.label.inversion = 0;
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
    standing: &[Vec<bool>],
    strays: &mut [Vec<Option<Stray>>],
) {
    let notes = &heard.slices()[heard.now()].notes;
    let is_stated = |(entry, spans): (&Reading, &Vec<bool>)| {
        spans.contains(&true) && sounding::state(notes, entry.label.chord())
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
fn over_figure_notes(heard: &Heard, entries: &[Reading], standing: &[Vec<bool>]) -> Vec<Option<Stray>> {
    let mut starts: FastHashMap<Chord, usize> = FastHashMap::default();
    let mut labels: Vec<Label> = Vec::new();
    for (entry, spans) in entries.iter().zip(standing) {
        let began = entry.spans.iter().zip(spans).filter(|(_, stands)| **stands).map(|(span, _)| span.start);
        if let Some(began) = began.min() {
            let start = starts.entry(entry.label.chord()).or_insert(began);
            *start = (*start).min(began);
            labels.push(entry.label);
        }
    }
    let slices = &heard.slices()[..=heard.last()];
    let basses_of = |(chord, start)| (chord, Basses::of(slices, heard.now(), chord, start));
    let basses: FastHashMap<Chord, Basses> = starts.into_iter().map(basses_of).collect();
    let figure_note = |label: Label| {
        let basses = basses.get(&label.chord())?;
        let (onset, note) = basses.figure_note(label.bass())?;
        let is_led = |other: &Label| {
            other.key == label.key && other.chord() == label.chord() && basses.is_lowest(other.bass())
        };
        labels.iter().any(is_led).then_some(Stray { onset, note, why: Why::FigureNote })
    };
    entries.iter().map(|entry| figure_note(entry.label)).collect()
}

/// Returns, for each span of each reading, whether the chord is one the notes sounding at the moment leave open
/// (`sounding::leave_open`), where every reading that stands leaves one of those notes outside its chord that does not
/// resolve within it (`unresolved`). Such readings do not account for the moment, so they do not tell against a chord that
/// holds all of its notes, though a member that identifies it is silent: there is "always a preference for considering
/// events as chord-tones rather than ornamental dissonances" (Temperley 2001, p. 153). Its key must be in play, its bass
/// heard, and no note keep it from the moment.
fn left_open(
    (heard, notes): (&Heard, &MomentNotes),
    (entries, unresolved): (&[Reading], &[Unresolved]),
    (standing, in_play): (&[Vec<bool>], &[Vec<bool>]),
    strays: &[Vec<Option<Stray>>],
) -> Vec<Vec<bool>> {
    let sounding = &heard.slices()[heard.now()].notes;
    let mut spans = standing.iter().flatten().zip(unresolved.iter().flatten());
    let is_accounted_for = spans.any(|(&stands, unresolved)| stands && unresolved.is_empty());
    let is_open = |entry: &Reading, (span, (&in_play, stray)): (&Span, (&bool, &Option<Stray>))| {
        in_play && stray.is_none() && notes.is_bass_borne_out(heard, &entry.label, span.start)
    };
    let of_entry = |((entry, in_play), strays): ((&Reading, &Vec<bool>), &Vec<Option<Stray>>)| {
        let label = &entry.label;
        let is_candidate = !is_accounted_for && sounding::leave_open(sounding, label.chord(), label.bass());
        let spans = entry.spans.iter().zip(in_play.iter().zip(strays));
        spans.map(|span| is_candidate && is_open(entry, span)).collect()
    };
    entries.iter().zip(in_play).zip(strays).map(of_entry).collect()
}

/// The hypotheses from which readings are offered for a moment, each with the reading it gives the moment, in the
/// order they were stored: no score orders them.
pub struct OfferPool {
    /// The hypotheses, in the order they were stored.
    pub hypotheses: Vec<KeyHypothesisId>,
    /// The reading that each of `hypotheses`, in the same order, gives the moment.
    pub readings: Vec<Option<Label>>,
    /// The futures of every history of the pool (`futures`), for the pool of the states at the moment.
    futures: Option<Arc<Futures>>,
    /// The keys that the futures turn to soon after the moment (`turns`), as found so far.
    turns: Turns,
    /// With futures: for each history of the pool, the members of its chord at the moment heard
    /// along each future that the notes bear out (`leave_out_pasts_sharpened`).
    members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>>,
    /// For diagnosis only: whether the notes bore out no reading of the moment, so that every reading in play was
    /// kept (`leave_out_pasts_sharpened`).
    none_borne_out: bool,
    /// For diagnosis only (`HARMO_OFFER_CLASSES`): for each history of the pool and its reading, whether the chord
    /// began earlier in a history that left the same state than in its own (`.0`), and whether the notes bear it
    /// out only over that longer span, not over its own (`.1`).
    extended: FastHashMap<(KeyHypothesisId, Label), (bool, bool)>,
}

impl OfferPool {
    fn of(hypotheses: Vec<KeyHypothesisId>, futures: Option<Arc<Futures>>) -> OfferPool {
        OfferPool {
            hypotheses,
            readings: Vec::new(),
            futures,
            turns: Turns::default(),
            members: FastHashMap::default(),
            none_borne_out: false,
            extended: FastHashMap::default(),
        }
    }

    /// Reads the reading that each hypothesis of the pool gives the moment.
    fn read(&mut self, heard: &Heard) {
        self.readings = self.hypotheses.iter().map(|&h| heard.reading_at(h, heard.now())).collect();
    }

    /// Returns the pool of the states held after the last slice heard, each with its own reading of the moment, less
    /// the readings the notes do not bear out, or `None` if no state is held there.
    pub fn heard(heard: &Heard) -> Option<Arc<OfferPool>> {
        OfferPool::shared(heard, false, None)
    }

    /// Returns the pool from which `config` offers the readings of the moment heard: the states held at the moment's
    /// slice that lead to a state held after the last slice heard, each with every way the music went on from it
    /// (`futures`), less the readings the notes do not bear out.
    pub fn for_offers(heard: &Heard, config: &OfferConfig) -> Option<Arc<OfferPool>> {
        let _unscored = crate::engine::unscored::forbid(true);
        OfferPool::shared(heard, true, config.pool_order)
    }

    /// Returns the pool gathered for the music heard, built once for the readers of a moment that ask for it together.
    fn shared(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<Arc<OfferPool>> {
        let (slices, now, last) = heard.identity();
        let key = (slices, now, last, along_futures, order);
        heard.shared_pools().get_or_build(key, || OfferPool::gathered(heard, along_futures, order))
    }

    fn gathered(heard: &Heard, along_futures: bool, order: Option<u64>) -> Option<OfferPool> {
        let mut pool = match along_futures {
            true => OfferPool::states_at_moment(heard)?,
            false => OfferPool::states_held(heard)?,
        };
        pool.leave_out_pasts_sharpened(heard);
        if let Some(seed) = order {
            pool.permute(seed ^ heard.now() as u64);
        }
        Some(pool)
    }

    /// Returns the states held after the last slice heard, in the order they were stored, with their readings of the
    /// moment.
    fn states_held(heard: &Heard) -> Option<OfferPool> {
        let held: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        held.first()?;
        let mut pool = OfferPool::of(held, None);
        pool.read(heard);
        Some(pool)
    }

    /// Returns the states held at the moment's slice that lead to a state held after the last slice heard, in the
    /// order they were stored, with their futures.
    fn states_at_moment(heard: &Heard) -> Option<OfferPool> {
        let held: Vec<KeyHypothesisId> = heard.latest_beam()?.iter().collect();
        held.first()?;
        // At the end of the piece one of the whole piece serves every moment.
        let from = if heard.is_over() { 0 } else { heard.now() };
        let futures = heard.shared_pools().futures.get_or_build(heard, || Futures::of(heard, from, &held));
        let mut pool = OfferPool::of(futures.states_at(heard), Some(futures));
        pool.read(heard);
        Some(pool)
    }

    /// Returns the pool from which the readings are offered, but keeping the pasts that the notes do not bear out:
    /// for diagnosis.
    pub fn with_every_past(heard: &Heard) -> Option<OfferPool> {
        OfferPool::states_at_moment(heard)
    }

    /// Puts the hypotheses and their readings in another order, the same for the same seed (`OfferConfig::pool_order`).
    fn permute(&mut self, seed: u64) {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for last in (1..self.hypotheses.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let other = (state % (last as u64 + 1)) as usize;
            self.hypotheses.swap(last, other);
            if self.readings.len() == self.hypotheses.len() {
                self.readings.swap(last, other);
            }
        }
    }

    /// Returns each hypothesis of the pool, in its order, with the reading it gives the moment.
    pub fn read_hypotheses(&self) -> impl Iterator<Item = (KeyHypothesisId, Option<Label>)> + '_ {
        self.hypotheses.iter().copied().zip(self.readings.iter().copied())
    }

    /// With futures, the hypotheses that follow a hypothesis of the pool, or one that follows it in turn, on the way to a
    /// state held at the report point, each with how it follows.
    pub fn next_of(&self, hypothesis: KeyHypothesisId) -> impl Iterator<Item = (KeyHypothesisId, Link)> + '_ {
        self.futures.iter().flat_map(move |futures| futures.next_of(hypothesis))
    }

    /// With futures, the last slice up to which the chord a hypothesis of the pool ends in goes
    /// on, on any of its futures (`Futures::chord_ends`), to the report point at most.
    pub fn chord_end(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Option<usize> {
        let ends = self.futures.as_ref()?.chord_ends(heard, hypothesis);
        ends.iter().map(|end| end.end.max(heard.now())).max()
    }

    /// Leaves out the readings of the moment that the notes heard do not bear out (`bear_out_over`).
    /// With futures, each state held at the moment's slice gives the readings it holds along its futures
    /// (`readings_along`), and one is borne out where the notes bear it out over any span of its chord, from where
    /// any history that left the state began it to where it ended on any future: the histories that leave one state
    /// are one, and which of them the search stored decides nothing (principle 5, decision 31). Elsewhere each
    /// history of the pool gives its own reading. Each faces the conditions any reading held faces.
    /// Where the notes bear out no reading of the moment, they tell none apart, and none is left out by them.
    /// Nor does a reading stand where a note sounding at the moment, struck under its chord and outside it, speaks for
    /// another chord (`stray_note`), unless that would leave no reading that the notes bear out. Its history goes on, and
    /// hears in its key the chord that the notes state there (`named_in_keys_held`). Where none that stands
    /// accounts for the notes of the moment, the chords that those notes leave open stand beside them (`left_open`).
    /// Nor does an inversion stand that only a note of a broken chord makes (`over_figure_notes`).
    /// A reading whose key is not in play by the report point is a common chord named before a sign that has not come
    /// (`key_in_play`; decision 6), and is left out as well; with futures, the key must be in play
    /// on a future along which the chord is borne out, not on another.
    fn leave_out_pasts_sharpened(&mut self, heard: &Heard) {
        let notes = MomentNotes::of(heard);
        let mut entries = match self.futures.as_ref() {
            Some(futures) => self.readings_along(heard, futures),
            None => self.own_readings(heard),
        };
        write_without_inversion_over_pedals(heard, &mut entries);
        let mut judged: FastHashMap<(usize, usize, Label), bool> = FastHashMap::default();
        let mut is_borne_out = |label: Label, (start, end): (usize, usize)| {
            *judged
                .entry((start, end, label))
                .or_insert_with(|| notes.bear_out_over(heard, &label, (start, end)))
        };
        let is_key_heard = |entry: &Reading, span: &Span| match span.key_in_play {
            Some(key_in_play) => key_in_play,
            None => key_in_play::is_heard(heard, entry.hypothesis, entry.label.key),
        };
        let in_play: Vec<Vec<bool>> = (entries.iter())
            .map(|entry| entry.spans.iter().map(|span| is_key_heard(entry, span)).collect())
            .collect();
        let borne: Vec<Vec<bool>> = (entries.iter().zip(&in_play))
            .map(|(entry, in_play)| {
                let spans = entry.spans.iter().zip(in_play);
                spans
                    .map(|(span, &in_play)| in_play && is_borne_out(entry.label, (span.start, span.end)))
                    .collect()
            })
            .collect();
        let mut strays = strays(heard, &entries);
        let unresolved = unresolved(heard, &entries);
        add_harmonies_outside(heard, (&entries, &unresolved), &without(&borne, &strays), &mut strays);
        let unstrayed = without(&borne, &strays);
        let strays_tell = unstrayed.iter().flatten().any(|&stands| stands);
        let named = match strays_tell {
            true => named_in_keys_held(heard, &entries, (&borne, &unstrayed)),
            false => Vec::new(),
        };
        let mut borne = if strays_tell { unstrayed } else { borne };
        let figure_notes = over_figure_notes(heard, &entries, &borne);
        for (spans, _) in borne.iter_mut().zip(&figure_notes).filter(|(_, note)| note.is_some()) {
            spans.fill(false);
        }
        let any_borne_out = borne.iter().flatten().any(|&borne| borne);
        self.none_borne_out = !any_borne_out;
        let open = left_open((heard, &notes), (&entries, &unresolved), (&borne, &in_play), &strays);
        if crate::engine::search::listener::trace::is_on() {
            let withheld = strays.iter().zip(&figure_notes).zip(&open);
            for ((entry, in_play), ((strays, figure_note), open)) in
                entries.iter().zip(&in_play).zip(withheld)
            {
                let span = |(span, &in_play): (&Span, &bool)| {
                    (span.start, span.end, in_play, is_borne_out(entry.label, (span.start, span.end)))
                };
                let spans = entry.spans.iter().zip(in_play).map(span).collect();
                crate::engine::search::listener::trace::offer_entry(
                    heard.now(),
                    entry.label,
                    spans,
                    any_borne_out,
                    strays.iter().flatten().next().copied().filter(|_| strays_tell).or(*figure_note),
                    (any_borne_out && open.contains(&true), bass_heard((heard, &notes), entry)),
                );
            }
        }
        let mut kept: Vec<(KeyHypothesisId, Option<Label>)> = Vec::new();
        let mut members: FastHashMap<(KeyHypothesisId, Label), Vec<u8>> = FastHashMap::default();
        for (((entry, borne), open), in_play) in entries.iter().zip(borne).zip(open).zip(in_play) {
            let passes: Vec<bool> = match any_borne_out {
                true => borne.iter().zip(open).map(|(&borne, open)| borne || open).collect(),
                false => in_play,
            };
            let passes_all = passes.clone();
            let along: Vec<u8> = entry
                .spans
                .iter()
                .zip(passes)
                .filter(|(_, passes)| *passes)
                .map(|(span, _)| span.members)
                .collect();
            if along.is_empty() {
                continue;
            }
            if diagnosing() {
                let own = heard.segment_at(entry.hypothesis, heard.now()).map(|s| s.heard.start as usize);
                let longer = |start: usize| own.is_some_and(|own| start < own);
                let mut by_extension = |span: &Span| {
                    longer(span.start) && own.is_some_and(|own| !is_borne_out(entry.label, (own, span.end)))
                };
                let flags = (
                    entry.spans.iter().any(|span| longer(span.start)),
                    entry.spans.iter().zip(&passes_all).any(|(span, pass)| *pass && by_extension(span)),
                );
                self.extended.insert((entry.hypothesis, entry.label), flags);
            }
            kept.push((entry.hypothesis, Some(entry.label)));
            members.insert((entry.hypothesis, entry.label), along);
        }
        for (hypothesis, label) in named {
            kept.push((hypothesis, Some(label)));
            let sounding = heard.slices()[heard.now()].notes.iter();
            let heard_members = sounding.filter_map(|note| label.chord().member_index_enharmonic(note.tpc));
            members
                .insert((hypothesis, label), vec![heard_members.fold(0u8, |set, member| set | 1 << member)]);
        }
        (self.hypotheses, self.readings) = kept.into_iter().unzip();
        if self.futures.is_some() {
            self.members = members;
        }
    }

    /// Returns the reading each hypothesis of the pool gives the moment in its own history, with the span of its
    /// chord there and the members heard in it.
    fn own_readings(&self, heard: &Heard) -> Vec<Reading> {
        let now = heard.now();
        let own = |(hypothesis, reading): (KeyHypothesisId, Option<Label>)| {
            let (label, segment) = (reading?, heard.segment_at(hypothesis, now)?);
            let (start, end) = chord_span(heard, (hypothesis, None), &segment);
            let members = segment.heard.members_heard;
            let span = Span { start, latest_start: start, end, members, key_in_play: None };
            Some(Reading { hypothesis, label, spans: vec![span] })
        };
        self.read_hypotheses().filter_map(own).collect()
    }

    /// Returns the readings each state of the pool gives the moment along its futures (`futures`): its chord, from
    /// the earliest slice at which a history that came to the state began it, to where it ends on each future, named
    /// as it is named there.
    fn readings_along(&self, heard: &Heard, futures: &Futures) -> Vec<Reading> {
        let now = heard.now();
        let mut readings: Vec<Reading> = Vec::new();
        for (hypothesis, reading) in self.read_hypotheses() {
            let (Some(own), Some(segment)) = (reading, heard.segment_at(hypothesis, now)) else { continue };
            let ends = match heard.segment(hypothesis).heard.start == segment.heard.start {
                true => futures.chord_ends(heard, hypothesis),
                false => {
                    let end = chord_span(heard, (hypothesis, None), &segment).1;
                    let members = segment.heard.members_heard;
                    let key_in_play = futures.tonics_through(hypothesis).holds(own.key.tonic);
                    vec![ChordEnd { end, members, label: own, key_in_play }]
                }
            };
            let start = futures.earliest_start(heard, hypothesis);
            let latest_start = futures.latest_start(heard, hypothesis);
            let mut labels: Vec<Label> = Vec::new();
            for end in &ends {
                if !labels.contains(&end.label) {
                    labels.push(end.label);
                }
            }
            for label in labels {
                let ends = ends.iter().filter(|end| end.label == label);
                let span = |end: &ChordEnd| Span {
                    start,
                    latest_start,
                    end: end.end.max(now),
                    members: end.members,
                    key_in_play: Some(end.key_in_play),
                };
                let spans = ends.map(span).collect();
                readings.push(Reading { hypothesis, label, spans });
            }
        }
        readings
    }

    /// With futures, the members of the chord that a history of the pool gives the moment with
    /// a reading, heard by the report point along each of its futures that the notes bear out.
    pub fn members_heard(&self, hypothesis: KeyHypothesisId, label: Label) -> Option<&[u8]> {
        self.futures.as_ref()?;
        self.members.get(&(hypothesis, label)).map(Vec::as_slice)
    }

    /// For diagnosis: whether the chord of a history's reading began earlier in a history that left its state, and
    /// whether the notes bear it out only over that longer span (`extended`).
    pub fn extended(&self, hypothesis: KeyHypothesisId, label: Label) -> (bool, bool) {
        self.extended.get(&(hypothesis, label)).copied().unwrap_or_default()
    }

    /// Whether the notes bore out no reading of the moment, so that every reading in play was kept (diagnosis).
    pub fn none_borne_out(&self) -> bool {
        self.none_borne_out
    }

    /// The futures of the histories of the pool, if it has them.
    pub fn futures(&self) -> Option<&Futures> {
        self.futures.as_deref()
    }

    /// Whether the pool has futures.
    pub fn has_futures(&self) -> bool {
        self.futures.is_some()
    }

    /// With futures, the keys other than `key` that those of a history of the pool turn to within
    /// `PIVOT_WINDOW` of the moment (`Futures::turns`).
    pub fn turns(&self, heard: &Heard, hypothesis: KeyHypothesisId, key: Key) -> Vec<Key> {
        let until = heard.slices()[heard.now()].start + PIVOT_WINDOW;
        let futures = self.futures.as_ref();
        futures.map_or(vec![], |futures| futures.turns(heard, (hypothesis, key), until, &self.turns))
    }
}
