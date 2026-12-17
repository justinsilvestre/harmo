//! A record of what the search that holds a listener state did with one reading of one moment, kept as the search
//! runs, for `harmo explain --trace`. It is off unless a trace is started, and changes nothing the search does: each
//! hook returns at once while it is off, and only reads what the search has computed while it is on.
//!
//! The record follows the reading from the measure before the moment to the report point:
//! - up to the moment, the interpretations whose chord is the reading's chord in its key: whether the notes proposed
//!   that chord and the vocabulary named it so, after which interpretations it opened and what kept it from opening
//!   after the others, and what became of each interpretation that held it;
//! - after the moment, the interpretations that hold the moment so, in their own history or among the pasts kept
//!   beside them (principle 5 of docs/design/listener-state.md), and what became of them;
//! - at any slice, the signs that brought a key into play, settled the opening reading or confirmed a key;
//! - at the report point, what the offering did with each reading of the moment in the reading's key and chord.
//!
//! The condition behind each event, with its decision and source, is in `conditions`.

pub mod conditions;
pub mod record;

use super::merge::{Held, opening_merged};
use super::opening::Stated;
use crate::engine::model::Reading;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::search::audit::Outcome;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::rules::chord::condition::Ruled;
use crate::rules::key::in_play::Sign;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
pub use record::{
    Fate, FateCount, KeyAtEntry, OfferEntry, Onward, Opening, Proposal, Record, Settle, SignHeard, Target,
};
use std::cell::{Cell, RefCell};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static RECORD: RefCell<Option<Record>> = const { RefCell::new(None) };
}

/// Starts a trace of the target, forgetting any trace before, on this thread.
pub fn start(target: Target) {
    RECORD.with(|r| *r.borrow_mut() = Some(Record::new(target)));
    ON.with(|on| on.set(true));
}

/// Stops the trace and returns what it recorded.
pub fn finish() -> Option<Record> {
    ON.with(|on| on.set(false));
    RECORD.with(|r| r.borrow_mut().take())
}

/// Reports whether a trace is being recorded on this thread.
pub fn is_on() -> bool {
    ON.with(Cell::get)
}

fn with_record(f: impl FnOnce(&mut Record)) {
    if is_on() {
        RECORD.with(|r| r.borrow_mut().as_mut().map(f));
    }
}

/// Returns the reading of the moment that a proposed hypothesis gives, with the reading of its own last segment, where
/// the trace follows it at the moment's slice: up to the moment, where its last segment holds the reading's chord in
/// its key; after it, where it grows from an interpretation that holds the moment so or from one of its pasts, or
/// where it names the moment's chord so itself, as a chord sounding when a key comes into play is named in that key
/// from where it began (decision 5).
fn followed(
    record: &Record,
    pending: &Pending,
    moment: &Moment,
    h: &PendingKeyHypothesis,
) -> Option<(Label, Label)> {
    let (index, target) = (moment.index, record.target);
    let own = pending.segment(h);
    if index <= target.at {
        let now = own.label();
        return (index >= target.from && target.holds_chord(&now)).then_some((now, now));
    }
    if index > target.until {
        return None;
    }
    let reading = segment_at(moment, h, &own, target.at)?.label();
    let carried = |id: KeyHypothesisId| record.carriers.contains(&id);
    let carries = carried(h.parent) || opening_merged(pending, h).iter().any(|m| carried(m.hypothesis));
    (carries || target.holds_chord(&reading)).then_some((reading, own.label()))
}

/// Returns the segment that a proposed hypothesis assigns to slice `at`.
fn segment_at(moment: &Moment, h: &PendingKeyHypothesis, own: &KeySegment, at: usize) -> Option<KeySegment> {
    if own.heard.start as usize <= at {
        return Some(*own);
    }
    let layers = moment.layers;
    let mut path = (h.previous != KeyHypothesisId::NONE).then(|| layers.key.path_back(h.previous));
    path.as_mut()?.map(|last| layers.segment(last)).find(|s| s.heard.start as usize <= at)
}

/// Records the fate of each hypothesis of `all` that is not in `kept`, as `fate` names it.
pub fn dropped(
    pending: &Pending,
    moment: &Moment,
    (all, kept): (&[PendingKeyHypothesis], &[PendingKeyHypothesis]),
    fate: &dyn Fn(&PendingKeyHypothesis) -> Fate,
) {
    with_record(|record| {
        let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
        let kept: std::collections::HashSet<_> = kept.iter().map(id).collect();
        for h in all.iter().filter(|h| !kept.contains(&id(h))) {
            if let Some((reading, now)) = followed(record, pending, moment, h) {
                let fate = record.noted.iter().find(|(n, _)| id(n) == id(h)).map_or_else(|| fate(h), |n| n.1);
                record.count(moment.index, (fate, reading, now));
            }
        }
        record.noted.clear();
    });
}

/// Notes why a test of the listener state drops a hypothesis, for the next call of `dropped`.
pub fn note(h: &PendingKeyHypothesis, fate: Fate) {
    with_record(|record| record.noted.push((*h, fate)));
}

/// Returns the fate of a hypothesis that the chord conditions drop: the condition that rules its chord out, or, where
/// none does, the test of a new chord's entry.
pub fn chord_fate(ruled: Option<Ruled>, line: bool) -> Fate {
    ruled.map_or(Fate::NoEntry { line }, Fate::Ruled)
}

/// Records what holding by state did with the hypotheses stated at the slice: which were held for their state, which
/// carried beside one held as another answer, which kept as pasts; which held ones follow the moment's reading on;
/// and, for those that open the reading's chord at the slice, the keys in play before and after it.
pub fn held(
    pending: &Pending,
    moment: &Moment,
    stated: &[Stated],
    (held, beside): (&[Held], &[(usize, Held)]),
) {
    with_record(|record| {
        let index = moment.index;
        let fate_of = |i: usize| {
            if held.iter().any(|h| h.stated == i) {
                Fate::Held
            } else if beside.iter().any(|(_, h)| h.stated == i) {
                Fate::Answer
            } else {
                Fate::Merged
            }
        };
        for (i, (h, (state, before))) in stated.iter().enumerate() {
            let Some((reading, now)) = followed(record, pending, moment, h) else { continue };
            record.count(index, (fate_of(i), reading, now));
            let opens = pending.segment(h).heard.start as usize == index;
            if opens && index <= record.target.at {
                record.keys.push(KeyAtEntry { slice: index, before: *before, after: state.play, reading });
            }
        }
        let kept = held.iter().chain(beside.iter().map(|(_, h)| h));
        record.pending_carriers = kept.map(|h| carries(record, pending, moment, h)).collect();
    });
}

/// Reports whether a hypothesis held for its state follows the moment's reading on: at the moment's slice, where it
/// gives the moment the reading's chord in its key; after it, where it or a history merged into it grows from one that
/// does.
fn carries(record: &Record, pending: &Pending, moment: &Moment, held: &Held) -> bool {
    let (index, target) = (moment.index, record.target);
    if index < target.at || index > target.until {
        return false;
    }
    if index == target.at {
        return target.holds_chord(&pending.segment(&held.hypothesis).label());
    }
    let carried = |id: KeyHypothesisId| record.carriers.contains(&id);
    let h = &held.hypothesis;
    let names_it = || {
        segment_at(moment, h, &pending.segment(h), target.at).is_some_and(|s| target.holds_chord(&s.label()))
    };
    carried(h.parent)
        || opening_merged(pending, h).iter().any(|m| carried(m.hypothesis))
        || held.pasts.iter().any(|m| carried(m.hypothesis))
        || names_it()
}

/// Records which of the hypotheses stored after the slice, in the order they were held, follow the moment's reading
/// on, and how many of them give the moment that reading in their own history.
pub fn committed(moment: &Moment, stored: &[KeyHypothesisId]) {
    with_record(|record| {
        let flags = std::mem::take(&mut record.pending_carriers);
        if moment.index < record.target.at || moment.index > record.target.until {
            return;
        }
        record.carriers = stored.iter().zip(flags).filter(|(_, c)| *c).map(|(&id, _)| id).collect();
        let (layers, at) = (moment.layers, record.target.at);
        let segment_at = |id: KeyHypothesisId| {
            layers.key.path_back(id).map(|h| layers.segment(h)).find(|s| s.heard.start as usize <= at)
        };
        let own: Vec<KeySegment> = (record.carriers.iter())
            .filter_map(|&id| segment_at(id).filter(|s| record.target.holds_chord(&s.label())))
            .collect();
        if moment.index == at {
            let mut starts: Vec<usize> = own.iter().map(|s| s.heard.start as usize).collect();
            starts.sort_unstable();
            starts.dedup();
            record.entry_starts = starts;
        }
        let states = record.carriers.len();
        record.onward.push(Onward { slice: moment.index, states, own: own.len(), held: stored.len() });
    });
}

/// Records, at a slice up to the moment, whether the notes proposed the reading's chord, whether the vocabulary names
/// it in the reading's key, and whether the key held of some interpretation admits that reading there.
pub fn proposed(
    moment: &Moment,
    chords: &[Chord],
    readings: &[Reading],
    admitted: &dyn Fn(&Reading) -> bool,
) {
    with_record(|record| {
        let (index, target) = (moment.index, record.target);
        if index < target.from || index > target.at {
            return;
        }
        let wanted = target.reading;
        let is_wanted = |r: &&Reading| {
            r.chord == wanted.chord()
                && r.function.key == wanted.key
                && r.function.tonicized == wanted.tonicized
        };
        let named: Vec<&Reading> = readings.iter().filter(is_wanted).collect();
        let proposal = Proposal {
            slice: index,
            chord: chords.contains(&wanted.chord()),
            named: !named.is_empty(),
            admitted: named.iter().any(|r| admitted(r)),
        };
        record.proposals.push(proposal);
    });
}

/// Records a new reading of the reading's chord in its key proposed at a slice up to the moment: after how many held
/// interpretations it opens, and for each held interpretation, the test that kept it from opening there, if any.
pub fn opening(moment: &Moment, reading: Label, parents: usize, tested: Vec<Option<Outcome>>) {
    with_record(|record| {
        let (index, target) = (moment.index, record.target);
        if index < target.from || index > target.at || !target.holds_chord(&reading) {
            return;
        }
        let mut kept_from: Vec<(Option<Outcome>, usize)> = Vec::new();
        for outcome in tested {
            match kept_from.iter_mut().find(|(o, _)| *o == outcome) {
                Some(entry) => entry.1 += 1,
                None => kept_from.push((outcome, 1)),
            }
        }
        record.openings.push(Opening { slice: index, reading, parents, kept_from });
    });
}

/// Records a sign that brings `key` into play at slice `at`, heard in `chord`, which began at slice `start`.
pub fn sign((start, at): (usize, usize), key: Key, sign: Sign, chord: Chord) {
    with_record(|record| {
        let heard = SignHeard { slice: at, start, key, sign, chord };
        if !record.signs.contains(&heard) {
            record.signs.push(heard);
        }
    });
}

/// Records how a sign settles an interpretation's opening reading on `key` at slice `at`.
pub fn settle_way(at: usize, key: Key, way: Settle) {
    with_record(|record| {
        if !record.settle_ways.contains(&(at, key, way)) {
            record.settle_ways.push((at, key, way));
        }
    });
}

/// Records the keys that signs settled the opening reading on, as of slice `at`.
pub fn opening_settled(at: usize, keys: &[Key]) {
    with_record(|record| {
        for &key in keys {
            if !record.settled.iter().any(|s| s.1 == key) {
                record.settled.push((at, key));
            }
        }
    });
}

/// Records a cadence in `key` confirmed as a new group begins at slice `at`.
pub fn confirmed(at: usize, key: Key) {
    with_record(|record| {
        if !record.confirmed.contains(&(at, key)) {
            record.confirmed.push((at, key));
        }
    });
}

/// Records what the offering found of a reading of the moment `now` in the reading's key and chord: the spans of its
/// chord, each with whether its key is in play there and whether the notes bear it out, and whether the notes bear out
/// any reading of the moment at all.
pub fn offer_entry(now: usize, label: Label, spans: Vec<(usize, usize, bool, bool)>, any_borne_out: bool) {
    with_record(|record| {
        if now == record.target.at && record.target.holds_chord(&label) {
            record.any_borne_out = Some(any_borne_out);
            record.offer_entries.push(OfferEntry { label, spans, lacks_member: None });
        }
    });
}

/// Records whether the offering left out a reading of the moment `now` as a seventh chord whose root or seventh has
/// not sounded.
pub fn offer_lacks(now: usize, label: Label, lacks: bool) {
    with_record(|record| {
        if now != record.target.at || !record.target.holds_chord(&label) {
            return;
        }
        match record.offer_entries.iter_mut().find(|e| e.label == label && e.lacks_member.is_none()) {
            Some(entry) => entry.lacks_member = Some(lacks),
            None => {
                record.offer_entries.push(OfferEntry { label, spans: Vec::new(), lacks_member: Some(lacks) })
            }
        }
    });
}
