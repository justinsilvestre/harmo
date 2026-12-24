//! A record of what the search did with a reading of one moment, kept as the search
//! runs, one record for each reading traced in the same search, for `harmo explain --trace`. It is off unless a trace is started, and changes nothing the search does: each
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
use crate::engine::search::evidence::{ByEvidence, Contradicted, Fits, all_contradicting};
use crate::engine::search::listener::chord::ChordsHeard;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::key_set::KeySet;
use crate::memory::key::play::{KeyPlay, Tonicized};
use crate::rules::chord::condition::RuledBy;
use crate::rules::chord::condition::stray::Stray;
use crate::rules::chord::proposal::Unproposed;
use crate::rules::key::in_play::Sign;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
pub use record::{
    BassHeard, Culprit, Fate, FateCount, KeyAtEntry, KeysHeld, LeftAt, LocalLeft, OfferEntry, Onward,
    Opening, Proposal, Record, Settle, SignHeard, Standing, Target, Tried,
};
use std::cell::{Cell, RefCell};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<Record>> = const { RefCell::new(Vec::new()) };
}

/// Starts a trace of each target in one search, forgetting any trace before, on this thread.
pub fn start(targets: &[Target]) {
    RECORDS.with(|r| *r.borrow_mut() = targets.iter().map(|&target| Record::new(target)).collect());
    ON.with(|on| on.set(true));
}

/// Stops the trace and returns what it recorded, a record for each target in the order given.
pub fn finish() -> Vec<Record> {
    ON.with(|on| on.set(false));
    RECORDS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// Reports whether a trace is being recorded on this thread.
pub fn is_on() -> bool {
    ON.with(Cell::get)
}

/// Runs `f` on the record of each target.
fn with_record(mut f: impl FnMut(&mut Record)) {
    if is_on() {
        RECORDS.with(|r| r.borrow_mut().iter_mut().for_each(&mut f));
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
    let carries = carried(h.parent) || opening_merged(pending, h).iter().any(|m| carried(*m));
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

/// Gives the ids of the rules that propose a chord at the slice, and for each that does not, its id and the tests it
/// fails.
pub type ProposersOf<'a> = dyn Fn(Chord) -> (Vec<&'static str>, Vec<(&'static str, Vec<Unproposed>)>) + 'a;

/// Names the fate of a hypothesis a test drops.
pub type FateOf<'a> = dyn Fn(&PendingKeyHypothesis) -> Fate + 'a;

/// Records the fate of each hypothesis of `all` that is not in `kept`, as `fate` names it.
pub fn dropped(
    pending: &Pending,
    moment: &Moment,
    (all, kept): (&[PendingKeyHypothesis], &[PendingKeyHypothesis]),
    fate: &FateOf<'_>,
) {
    with_record(|record| {
        let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
        let kept: std::collections::HashSet<_> = kept.iter().map(id).collect();
        for h in all.iter().filter(|h| !kept.contains(&id(h))) {
            if let Some((reading, now)) = followed(record, pending, moment, h) {
                let fate = record.noted.iter().find(|(n, _)| id(n) == id(h)).map_or_else(|| fate(h), |n| n.1);
                record.count(moment.index, (fate, reading, now), None, Vec::new());
            }
        }
        record.noted.clear();
        let out = std::mem::take(&mut record.pending_opening_out);
        record.opening_out.extend(out.into_iter().map(|(key, notes)| (moment.index, key, notes)));
    });
}

/// Notes that an opening reading of `key` leaves play because notes of the slice lie outside its scale, for the next
/// call of `dropped`.
pub fn opening_out(key: Key, slice: &crate::score::slicing::Slice) {
    with_record(|record| {
        if record.pending_opening_out.iter().any(|(k, _)| *k == key) {
            return;
        }
        let mut outside: Vec<crate::pitch::Tpc> = Vec::new();
        for note in slice.notes.iter().filter(|n| !key.is_scale_tone(n.tpc)) {
            if !outside.contains(&note.tpc) {
                outside.push(note.tpc);
            }
        }
        record.pending_opening_out.push((key, outside));
    });
}

/// Notes why a test of the listener state drops a hypothesis, for the next call of `dropped`.
pub fn note(h: &PendingKeyHypothesis, fate: Fate) {
    with_record(|record| record.noted.push((*h, fate)));
}

/// Records what was decided of the hypotheses proposed at the slice by their chords: each one left out, and whether the
/// notes fit no chord that any holds or could hear begin there, so that each goes on with the chord it held.
pub fn contradicted(pending: &Pending, moment: &Moment, heard: &ChordsHeard, decided: &ByEvidence) {
    with_record(|record| {
        if decided.kept.iter().any(|(_, why)| *why == Fits::NothingFits) {
            record.unfitted.push(moment.index);
        }
        for (h, why) in &decided.left_out {
            let Some((reading, now)) = followed(record, pending, moment, h) else { continue };
            let every = all_contradicting(pending, moment, heard, h);
            debug_assert_eq!(every.first(), Some(why));
            let also = every.into_iter().skip(1).map(Fate::from).collect();
            let culprit = match why {
                Contradicted::Ruled(RuledBy { note, .. }) => *note,
                Contradicted::NoEntry(_) => None,
            };
            let culprit = culprit.map(|note| Culprit::of(note, (moment.slices, moment.index)));
            record.count(moment.index, ((*why).into(), reading, now), culprit, also);
        }
    });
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
        if index <= record.target.at {
            let key = record.target.reading.key;
            let mut standing = Standing::default();
            for h in held.iter().chain(beside.iter().map(|(_, h)| h)) {
                let play = h.state.play;
                standing.opening |= play.opening && play.established == key;
                standing.established |= !play.opening && play.established == key;
                standing.local |= play.locals.has_tonic(key.tonic);
            }
            if record.standing.last().map(|s| s.1) != Some(standing) {
                record.standing.push((index, standing));
            }
        }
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
            record.count(index, (fate_of(i), reading, now), None, Vec::new());
            let opens = pending.segment(h).heard.start as usize == index;
            if opens && index <= record.target.at {
                record.keys.push(KeyAtEntry { slice: index, before: *before, after: state.play, reading });
            }
        }
        let kept = held.iter().chain(beside.iter().map(|(_, h)| h));
        record.pending_carriers = kept.clone().map(|h| carries(record, pending, moment, h)).collect();
        record.pending_left = match index <= record.target.at {
            true => kept.map(|h| left_at(record, pending, (index, stated), h)).collect(),
            false => Vec::new(),
        };
    });
}

/// Where the reading's key last left, as a local key, the interpretations that lead to a hypothesis held at slice
/// `index`: there, where it was a local key of the state before and is not of the state after; else where it last
/// left those the hypothesis grew from, its own and the pasts merged into it, the latest of them.
fn left_at(
    record: &Record,
    pending: &Pending,
    (index, stated): (usize, &[Stated]),
    held: &Held,
) -> Option<LeftAt> {
    let tonic = record.target.reading.key.tonic;
    let (after, before) = (stated[held.stated].1.0.play, stated[held.stated].1.1);
    let stands = after.locals.has_tonic(tonic) || after.established.tonic == tonic;
    if stands {
        return None;
    }
    if before.locals.has_tonic(tonic) {
        let sign = (record.signs.iter()).find(|s| {
            s.slice == index && s.key.tonic != tonic && after.locals.keys().any(|k| k.tonic == s.key.tonic)
        });
        let begins = pending.segment(&held.hypothesis).heard.start as usize == index;
        let lapses = begins
            && before.locals.each().any(|(key, stage)| {
                key.is_some_and(|k| k.tonic == tonic) && stage == Tonicized::AtResolution
            });
        let why = match sign {
            Some(&sign) => LocalLeft::Replaced(sign, before.established),
            None if lapses => LocalLeft::Lapsed,
            None => LocalLeft::GoesOn,
        };
        return Some((index, vec![why]));
    }
    let from = std::iter::once(held.hypothesis.parent).chain(held.pasts.iter().copied());
    latest(from.filter_map(|id| record.left_by.get(&id)))
}

/// The latest of the places where a key left interpretations, with every way it left them there.
fn latest<'a>(lefts: impl Iterator<Item = &'a LeftAt>) -> Option<LeftAt> {
    lefts.fold(None, |latest, (at, why)| match latest {
        Some((was, _)) if was > *at => latest,
        Some((was, mut whys)) if was == *at => {
            for w in why {
                if !whys.contains(w) {
                    whys.push(*w);
                }
            }
            Some((was, whys))
        }
        _ => Some((*at, why.clone())),
    })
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
        || opening_merged(pending, h).iter().any(|m| carried(*m))
        || held.pasts.iter().any(|m| carried(*m))
        || names_it()
}

/// Records which of the hypotheses stored after the slice, in the order they were held, follow the moment's reading
/// on, and how many of them give the moment that reading in their own history.
pub fn committed(moment: &Moment, stored: &[KeyHypothesisId]) {
    with_record(|record| {
        let flags = std::mem::take(&mut record.pending_carriers);
        let lefts = std::mem::take(&mut record.pending_left);
        if moment.index <= record.target.at {
            record.left_by =
                (stored.iter().zip(lefts)).filter_map(|(&id, left)| left.map(|left| (id, left))).collect();
            if moment.index == record.target.at {
                record.local_left = latest(record.left_by.values());
            }
        }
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
    (admitted, by): (&dyn Fn(&Reading) -> bool, &ProposersOf<'_>),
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
        let (by, missed) = by(wanted.chord());
        let proposal = Proposal {
            slice: index,
            chord: chords.contains(&wanted.chord()),
            named: !named.is_empty(),
            admitted: named.iter().any(|r| admitted(r)),
            by,
            missed,
        };
        record.proposals.push(proposal);
    });
}

/// Reports whether the trace follows a new reading proposed at the moment's slice: the reading's chord in its key, at
/// a slice from the measure before the moment up to it.
pub fn follows_opening(moment: &Moment, reading: &Label) -> bool {
    let mut follows = false;
    with_record(|record| follows |= follows_opening_in(record, moment, reading));
    follows
}

/// Records a new reading of the reading's chord in its key proposed at a slice up to the moment: after how many held
/// interpretations it opens, and what became of it after each held interpretation.
pub fn opening(moment: &Moment, reading: Label, parents: usize, tried: Vec<Tried>) {
    with_record(|record| {
        if !follows_opening_in(record, moment, &reading) {
            return;
        }
        let mut grouped: Vec<(Tried, usize)> = Vec::new();
        for one in tried.iter().cloned() {
            match grouped.iter_mut().find(|(t, _)| *t == one) {
                Some(entry) => entry.1 += 1,
                None => grouped.push((one, 1)),
            }
        }
        record.openings.push(Opening { slice: moment.index, reading, parents, tried: grouped });
    });
}

fn follows_opening_in(record: &Record, moment: &Moment, reading: &Label) -> bool {
    let (index, target) = (moment.index, record.target);
    index >= target.from && index <= target.at && target.holds_chord(reading)
}

/// Returns the keys that the history ending in `hypothesis`, stored at the slice before `index`, holds once its last
/// segment closes (`play`), with the first slice since which it has held each, as its own history shows: the keys in
/// play stored at each slice of it (`KeyMemories::keys_now`).
pub fn keys_held(moment: &Moment, hypothesis: KeyHypothesisId, play: KeyPlay) -> KeysHeld {
    let layers = moment.layers;
    let chain = std::iter::successors((hypothesis != KeyHypothesisId::NONE).then_some(hypothesis), |&h| {
        Some(layers.key.get(h).parent).filter(|&p| p != KeyHypothesisId::NONE)
    });
    let plays: Vec<KeyPlay> =
        chain.map_while(|h| layers.key_memory.keys_now(h).map(|now| now.play)).collect();
    let slice_of = |steps: usize| (moment.index - 1).saturating_sub(steps);
    let same = |p: &KeyPlay| p.established == play.established && p.opening == play.opening;
    let run = plays.iter().take_while(|p| same(p)).count().max(1);
    let since = slice_of(run - 1);
    let settled_at_since = !play.opening && plays.get(run).is_some_and(|p| p.opening);
    let local_since = |key: Key| {
        let run = plays.iter().take_while(|p| p.locals.has_tonic(key.tonic)).count().max(1);
        (key, slice_of(run - 1))
    };
    let locals = play.locals.keys().map(local_since).collect();
    KeysHeld { established: play.established, opening: play.opening, since, settled_at_since, locals }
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

/// Records the keys that every history gives up at slice `at` for the key `to` of a cadence heard before.
pub fn given_up(at: usize, keys: KeySet, to: Key) {
    with_record(|record| record.given_up.extend(keys.iter().map(|key| (at, key, to))));
}

/// Records what the offering found of a reading of the moment `now` in the reading's key and chord: the spans of its
/// chord, each with whether its key is in play there and whether the notes bear it out, and whether the notes bear out
/// any reading of the moment at all, the note that keeps it from the moment, if any, whether the notes of the moment leave
/// its chord open, and what stands for the bass of its chord.
pub fn offer_entry(
    now: usize,
    label: Label,
    spans: Vec<(usize, usize, bool, bool)>,
    any_borne_out: bool,
    stray: Option<Stray>,
    (is_left_open, bass): (bool, BassHeard),
) {
    with_record(|record| {
        if now == record.target.at && record.target.holds_chord(&label) {
            record.any_borne_out = Some(any_borne_out);
            record.offer_entries.push(OfferEntry {
                label,
                spans: spans.clone(),
                stray,
                is_left_open,
                bass,
                lacks_member: None,
                too_costly: None,
            });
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
            None => record.offer_entries.push(OfferEntry {
                label,
                spans: Vec::new(),
                stray: None,
                is_left_open: false,
                bass: BassHeard::AtMoment,
                lacks_member: Some(lacks),
                too_costly: None,
            }),
        }
    });
}

/// Records why the offering left out a reading of the moment `now` as too costly to believe beside the cheapest.
pub fn offer_too_costly(now: usize, label: Label, reason: &str) {
    with_record(|record| {
        if now != record.target.at || !record.target.holds_chord(&label) {
            return;
        }
        match record.offer_entries.iter_mut().find(|e| e.label == label) {
            Some(entry) => entry.too_costly = Some(reason.to_string()),
            None => record.offer_entries.push(OfferEntry {
                label,
                spans: Vec::new(),
                stray: None,
                is_left_open: false,
                bass: BassHeard::AtMoment,
                lacks_member: None,
                too_costly: Some(reason.to_string()),
            }),
        }
    });
}
