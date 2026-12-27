//! The reasons that the search gives at a slice: what suggested a chord, what kept a reading from opening, and what dropped
//! an interpretation.

use super::Checked;
use super::only::{Only, add};
use harmo::engine::chord::change::stated;
use harmo::engine::chord::hooks::ChordSliceContext;
use harmo::engine::chord::listening::{ChordListening, Unresolved};
use harmo::engine::layers::Layers;
use harmo::engine::model::{ChordHypothesisId, ChordSegment};
use harmo::engine::moment::Moment;
use harmo::engine::parents::opens::{KeptOut, OpensAfter};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::Config;
use harmo::engine::search::again::HeardAgain;
use harmo::engine::search::exits::Exits;
use harmo::engine::search::listener::chord::context_of;
use harmo::engine::search::listener::keys::{NotCommon, NotInPlay, OutOfPlay, named_in_mode};
use harmo::engine::search::listener::opening::{OutOfOpening, Stated};
use harmo::engine::search::proposals::Opening;
use harmo::pitch::pitch_class;
use harmo::rules::chord::condition::change::{follow, sounds_another_chord};
use harmo::rules::chord::condition::stated::{Unstated, missing};
use harmo::rules::chord::condition::unresolved::{NoKind, PendingLines, carried, pedal_left, struck};
use harmo::rules::chord::condition::{Ruled, RuledBy};
use harmo::rules::grounds::HeardNote;
use harmo::rules::key::mode::begin_search;
use harmo::rules::key::opening::{note_outside, note_outside_so_far};
use harmo::rules::key::sign::{
    NoSign, NotesAhead, Sign, has_accidental_ahead, is_diatonic_chord, sign_of_heard,
};
use harmo::score::lines::is_same_line;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::Chord;
use std::collections::HashSet;

/// Checks every reason that the search gave at a slice, each once for the chord or key it is given for.
pub fn check(
    (layers, only): (&Layers, &mut Only),
    index: usize,
    (rules, config): (&RuleSet, &Config),
    checked: &mut Checked,
) {
    let again = match HeardAgain::at((layers, only.all), index, (rules, config)) {
        Ok(again) => again,
        Err(differs) => return checked.count("heard again", false, || differs.to_string()),
    };
    let at = At { layers, index };
    for proposed in &again.proposals.chords {
        at.check_suggested(only, rules, (proposed.chord, &rules.chord.ids_of(proposed.by)), checked);
    }
    at.check_kept_out(only, &again, checked);
    let mut seen = HashSet::new();
    for (hypothesis, why) in &again.heard.by_chord {
        let read = again.heard.pending.chord.get(hypothesis.reads);
        if seen.insert(hypothesis.reads) {
            at.check_ruled(only, (&read.unit, read.parent), why, checked);
        }
    }
    let mut seen = HashSet::new();
    for (stated, why) in &again.heard.holding.by_opening {
        if seen.insert(stated.1.0.play.established) {
            at.check_out_of_opening(only, stated, why, checked);
        }
    }
    let mut seen = HashSet::new();
    for (stated, why) in &again.heard.holding.by_key {
        let state = &stated.1.0;
        if seen.insert((state.function.key, state.play, state.chord, why.kind())) {
            at.check_out_of_play(only, stated, why, checked);
        }
    }
}

trait Kind {
    fn kind(&self) -> &'static str;
}

impl Kind for OutOfPlay {
    fn kind(&self) -> &'static str {
        match self {
            OutOfPlay::OpeningKeyLacks(_) => "OpeningKeyLacks",
            OutOfPlay::NotInPlay(NotInPlay { other_mode: Some(_), .. }) => "NotInPlay, in the other mode",
            OutOfPlay::NotInPlay(_) => "NotInPlay",
            OutOfPlay::PivotUnborne(_) => "PivotUnborne",
        }
    }
}

impl Kind for Ruled {
    fn kind(&self) -> &'static str {
        match self {
            Ruled::NoKind => "NoKind",
            Ruled::UnansweredAnticipation => "UnansweredAnticipation",
            Ruled::ChangeByLeap => "ChangeByLeap",
            Ruled::ChangeAfterRest => "ChangeAfterRest",
            Ruled::ChangeNotReturned => "ChangeNotReturned",
            Ruled::Unstated(harmo::rules::chord::condition::stated::Missing::Altered) => "Unstated, altered",
            Ruled::Unstated(_) => "Unstated, silent",
        }
    }
}

/// A slice of a search.
struct At<'a> {
    layers: &'a Layers,
    index: usize,
}

impl At<'_> {
    /// Checks that each rule that proposed a chord proposes it from the notes it reports alone.
    fn check_suggested(
        &self,
        only: &mut Only,
        rules: &RuleSet,
        (chord, ids): (Chord, &[&'static str]),
        checked: &mut Checked,
    ) {
        let index = self.index;
        let suggested = rules.chord.suggested_by(only.all, index, chord);
        let named: Vec<&str> = suggested.iter().map(|(id, _)| *id).collect();
        checked.count("proposers", named == ids, || format!("slice {index}, {chord:?}: {named:?}, {ids:?}"));
        for (id, by) in &suggested {
            // A note goes on until its pitch stops in every voice.
            let held = by.notes().flat_map(|note| held_on(only.all, note));
            let notes: Vec<HeardNote> = by.notes().chain(held).collect();
            let alone = rules.chord.suggested_by(only.hears(notes).slices(), index, chord);
            let stands = alone.iter().any(|(other, _)| other == id);
            checked.count(id, stands, || format!("slice {index}, {chord:?}: {by:?}"));
        }
    }

    /// Checks what the searches for a sign of a reading's key found from each key held.
    fn check_signs(
        &self,
        only: &mut Only,
        (opening, decided): (&Opening, &OpensAfter),
        exits: &Exits,
        checked: &mut Checked,
    ) {
        let (index, reading) = (self.index, &opening.reading);
        let mut seen = HashSet::new();
        for exit in &exits.keys {
            let previous = exit.segment.map(|segment| segment.reading());
            for (held, found) in decided.signs.after(exit, reading.function.key) {
                if !seen.insert((held, found)) {
                    continue;
                }
                let sign = |slices: &[Slice]| {
                    sign_of_heard(
                        held,
                        previous,
                        (reading, opening.bass),
                        (slices, index, &NotesAhead::default()),
                    )
                };
                let (kind, stands) = match found {
                    Ok(by) => {
                        // A six-four's bass is told from every lowest note since it was last heard, up to the leading tone over it.
                        let last = by.also.iter().map(HeardNote::slice).max().unwrap_or(index);
                        let first = by.also.iter().map(HeardNote::slice).fold(index, usize::min);
                        let lowest = (first..=last).filter_map(|at| HeardNote::lowest(only.all, at));
                        let lowest: Vec<HeardNote> =
                            lowest.filter(|_| by.sign == Sign::TonicSixFour).collect();
                        let alone = sign(only.hears(by.notes().chain(lowest)).slices());
                        ("Sign", alone.map(|other| other.sign) == Ok(by.sign))
                    }
                    Err(why @ NoSign::ForeignSilent(member)) => {
                        ("NoSign, a note silent", sign(&only.with(index, (member, false))) != Err(why))
                    }
                    Err(why) => ("NoSign", sign(only.all) == Err(why)),
                };
                checked
                    .count(kind, stands, || format!("slice {index}, {reading:?} from {held:?}: {found:?}"));
            }
        }
    }

    fn check_kept_out(&self, only: &mut Only, again: &HeardAgain, checked: &mut Checked) {
        let index = self.index;
        for (reading, why) in &again.proposals.unentered {
            let (key, chord) = (reading.function.key, reading.chord);
            let outside: Vec<_> = why.outside(chord).collect();
            let stands = !outside.is_empty()
                && chord.members().all(|member| outside.contains(&member) != key.is_scale_tone(member));
            checked.count("NotAdmitted", stands, || format!("slice {index}, {reading:?}: {why:?}"));
        }
        let mut seen = HashSet::new();
        for (opening, decided) in again.proposals.openings.iter().zip(&again.opens) {
            self.check_signs(only, (opening, decided), &again.exits, checked);
            for &(position, why) in &decided.left_out {
                let (key, chord) = (opening.reading.function.key, opening.reading.chord);
                let exit = &again.exits.keys[position];
                match why {
                    KeptOut::OutsideFirstScale(note) if seen.insert((exit.chord_hypothesis, chord, note)) => {
                        let found = note_outside(key, only.hears([note]).slices(), index);
                        let stands = found.map(HeardNote::tpc) == Some(note.tpc());
                        checked.count("OutsideFirstScale", stands, || {
                            format!("slice {index}, {key:?}: {note:?}")
                        });
                    }
                    KeptOut::PedalLeft(line) if seen.insert((exit.chord_hypothesis, chord, line.note)) => {
                        let heard = &exit.segment.expect("a pedal lies under a chord").heard.listening;
                        only.hears(line.notes());
                        let held: Vec<Unresolved> =
                            pending(heard, line.note).map(|held| placed(only, held)).collect();
                        let before = ChordListening::default().with_unresolved(&held);
                        let lines = PendingLines::default();
                        let stands = pedal_left((only.slices(), index, &lines), &before, chord).is_some();
                        checked.count("PedalLeft", stands, || format!("slice {index}, {chord:?}: {line:?}"));
                    }
                    _ => {}
                }
            }
        }
    }

    /// Checks a reason that a chord is ruled out. What the interpretation holds of the chord stays as it is.
    fn check_ruled(
        &self,
        only: &mut Only,
        (segment, parent): (&ChordSegment, ChordHypothesisId),
        why: &RuledBy,
        checked: &mut Checked,
    ) {
        let (layers, index, ruled) = (self.layers, self.index, why.ruled());
        let is_opening = segment.start as usize == index;
        let before = if is_opening { ChordListening::default() } else { segment.listening };
        let mut stands = match why {
            RuledBy::Unstated(Unstated::Silent { member, .. }) => {
                let slices = only.with(index, (*member, false));
                let context = context_of(&Moment { slices: &slices, index, layers }, segment);
                let members_heard = context.members_heard;
                let still = missing(&ChordSliceContext { members_heard, ..context });
                !matches!(still, Some(Unstated::Silent { member: other, .. }) if other == *member)
            }
            RuledBy::Unstated(Unstated::Altered { .. }) => {
                only.hears(why.notes());
                let context = context_of(&Moment { slices: only.slices(), index, layers }, segment);
                missing(&ChordSliceContext { members_heard: 0b1111, ..context }).map(RuledBy::Unstated)
                    == Some(RuledBy::Unstated(self.placed(only, why)))
            }
            RuledBy::NoKind(note) | RuledBy::UnansweredAnticipation(note) => {
                let pedal =
                    note.began_in.iter().flat_map(|began| pedal_since(only.all, began.since, note.line.note));
                only.hears(why.notes().into_iter().chain(pedal));
                let context = context_of(&Moment { slices: only.slices(), index, layers }, segment);
                let heard = note.line.note;
                let by = match pending(&before, heard).next().filter(|_| heard.slice() < index) {
                    Some(held) => carried(&context, placed(only, held)),
                    None => struck(&context, only.place(heard.slice(), heard.place())),
                };
                // Where the other voices are silent, a line may also seem to enter from a rest of all or stop at one.
                let is_same = |why: NoKind| match why {
                    NoKind::EntersFromRest | NoKind::StopsAtRest => note.why != NoKind::PedalLeft,
                    _ => why == note.why,
                };
                by.err().is_some_and(|by| by.ruled() == ruled && by.note().is_some_and(|n| is_same(n.why)))
            }
            RuledBy::ChangeByLeap(_) | RuledBy::ChangeAfterRest(_) | RuledBy::ChangeNotReturned(_) => {
                only.hears(why.notes());
                let context = context_of(&Moment { slices: only.slices(), index, layers }, segment);
                follow(&context, before.change).err().map(|by| by.ruled()) == Some(ruled)
            }
        };
        if let RuledBy::ChangeNotReturned(why) = why {
            // The chords that brought the change in are those whose members the interpretation holds.
            let others = stated((layers, only.all), parent);
            let is_held = |tpc| why.change.other & 1 << pitch_class(tpc) != 0;
            stands &= !others.is_empty() && others.iter().all(|other| other.chord.members().all(is_held));
            for other in others {
                let at = other.notes.iter().next().expect("a chord has notes").slice();
                let slice = &only.hears(other.notes()).slices()[at];
                stands &= sounds_another_chord(slice, segment.chord)
                    || other.chord.members().all(|tpc| segment.chord.member_index_enharmonic(tpc).is_some());
            }
        }
        checked.count(ruled.kind(), stands, || format!("slice {index}, {segment:?}: {why:?}"));
    }

    /// Returns what tells that a member sounds altered as the rule gives it where only its notes are heard.
    fn placed(&self, only: &Only, why: &RuledBy) -> Unstated {
        let RuledBy::Unstated(Unstated::Altered { member, by }) = *why else { unreachable!("of that kind") };
        let note = |note: HeardNote| {
            HeardNote::at(only.slices(), (note.slice(), only.place(note.slice(), note.place())))
        };
        let (before, next) = (by.before.map(note), by.next.map(note));
        let by = harmo::rules::grounds::NoteInLine { note: note(by.note), before, next };
        Unstated::Altered { member, by }
    }

    fn check_out_of_opening(
        &self,
        only: &mut Only,
        (_, (state, _)): &Stated,
        why: &OutOfOpening,
        checked: &mut Checked,
    ) {
        let (index, key) = (self.index, state.play.established);
        let (kind, stands) = match why {
            OutOfOpening::OutsideScale(note, held) => {
                let found = note_outside(key, only.hears([*note]).slices(), index);
                ("OutsideScale", *held == key && found.map(HeardNote::tpc) == Some(note.tpc()))
            }
            OutOfOpening::SettledElsewhere(settled, held) => {
                let is_settled = self.layers.keys_heard[index].by_all.settled.contains(settled);
                ("SettledElsewhere", is_settled && *held == key && settled.key != key && state.play.opening)
            }
        };
        checked.count(kind, stands, || format!("slice {index}, {key:?}: {why:?}"));
    }

    fn check_out_of_play(
        &self,
        only: &mut Only,
        (hypothesis, (state, _)): &Stated,
        why: &OutOfPlay,
        checked: &mut Checked,
    ) {
        let (index, key) = (self.index, state.function.key);
        let stands = match why {
            OutOfPlay::OpeningKeyLacks(note) => {
                note_outside_so_far(key, only.hears([*note]).slices(), index).is_some()
            }
            OutOfPlay::NotInPlay(why) => {
                let third = why.other_mode.and_then(|other| other.third);
                only.hears(third.map(|third| third.note));
                if third.is_some() {
                    // What was remembered of the thirds is of the notes heard before in the same slices.
                    begin_search();
                }
                let keys = named_in_mode((why.held, why.locals), key, (only.slices(), index));
                let mode = |other: Option<harmo::engine::search::listener::keys::OtherMode>| {
                    other.map(|other| (other.in_play, other.third.map(|third| third.mode)))
                };
                keys.map_err(mode) == Err(mode(why.other_mode))
                    && why.not_common.is_none_or(|not| self.is_not_common(only, (state.chord, key), why, not))
            }
            OutOfPlay::PivotUnborne(pivot) => {
                let before = self.layers.segment(hypothesis.parent);
                let named = named_in_mode(
                    (state.play.established, state.play.locals),
                    pivot.named,
                    (only.all, index),
                );
                (before.heard.chord, before.function.key) == (pivot.chord.chord, pivot.named)
                    && pivot.named != key
                    && named.is_err()
            }
        };
        checked.count(why.kind(), stands, || format!("slice {index}, {:?} in {key:?}: {why:?}", state.chord));
    }

    /// Checks why a chord is no common chord before a sign of the key. Where no note of the key foreign to the key held was
    /// found ahead, one that is added must be.
    fn is_not_common(
        &self,
        only: &Only,
        (chord, key): (Chord, harmo::theory::key::Key),
        why: &NotInPlay,
        not: NotCommon,
    ) -> bool {
        match not {
            NotCommon::NotInKey => !is_diatonic_chord(chord, key),
            NotCommon::NotInHeld => !is_diatonic_chord(chord, why.held),
            NotCommon::NothingAhead => {
                let is_foreign = |&tpc: &i32| key.is_scale_tone(tpc) && !why.held.is_scale_tone(tpc);
                let Some(foreign) = (-20..=20).find(is_foreign) else { return true };
                let mut heard = vec![only.all[self.index].clone()];
                let lacks = !has_accidental_ahead(why.held, key, &heard, 0);
                add(&mut heard[0], foreign, false);
                lacks && has_accidental_ahead(why.held, key, &heard, 0)
            }
        }
    }
}

/// Returns the notes by which the pitch of a note is held on after it, in any voice.
fn held_on(slices: &[Slice], note: HeardNote) -> Vec<HeardNote> {
    let midi = note.note(slices).midi;
    let held = |at| HeardNote::find(slices, at, |other| other.midi == midi && !other.attacked);
    (note.slice() + 1..slices.len()).map_while(held).collect()
}

/// Returns the notes by which a line goes on with the pitch class of a pedal point, from the note where that began to the one
/// given.
fn pedal_since(slices: &[Slice], began: HeardNote, pedal: HeardNote) -> Vec<HeardNote> {
    let line = pedal.note(slices);
    let is_pedal =
        |note: &SliceNote| is_same_line(note, line) && pitch_class(note.tpc) == pitch_class(line.tpc);
    (began.slice()..pedal.slice()).filter_map(|at| HeardNote::find(slices, at, is_pedal)).collect()
}

/// Returns the note held as of a kind not yet shown that is the note given.
fn pending(listening: &ChordListening, note: HeardNote) -> impl Iterator<Item = Unresolved> + '_ {
    listening.unresolved().filter(move |held| (held.onset, held.note) == (note.slice(), note.place()))
}

/// Returns a note held as of a kind not yet shown, at the place it has where only the notes given are heard.
fn placed(only: &Only, held: Unresolved) -> Unresolved {
    Unresolved { note: only.place(held.onset, held.note), ..held }
}
