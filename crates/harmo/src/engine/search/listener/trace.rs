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
pub mod keys_came;
pub mod record;

use super::keys::Named;
use super::merge::{Held, HeldAfter, MergedInto, opening_merged};
use super::opening::{OutOfOpening, Stated};
use crate::engine::decision::Reason;
use crate::engine::model::Reading;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::evidence::{ByEvidence, Fits, all_contradicting};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::proposals::{ProposedChord, Readings};
use crate::memory::key::play::{KeyPlay, Tonicized};
use crate::offers::offer::filter::Unheard;
use crate::offers::offer::pool::reasons::{LeftOut, Outcome};
use crate::offers::offered::by_states::Given;
use crate::offers::offered::reasons::{LetIn, NotOffered};
use crate::rules::key::given_up::KeysLeft;
use crate::rules::key::in_play::is_own_chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use keys_came::KeysCame;
pub use keys_came::{Came, KeyEvent, KeyHeard, KeyStands, Stands};
pub use record::{
    Culprit, Fate, FateCount, GivenUp, KeyNamed, KeysHeld, LeftAt, LocalLeft, OfferEntry, Onward, Opening,
    Proposal, Record, Settle, Standing, Target, Tried,
};
use std::cell::{Cell, RefCell};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<Record>> = const { RefCell::new(Vec::new()) };
    static KEYS: RefCell<KeysCame> = RefCell::new(KeysCame::default());
}

/// Starts a trace of each target in one search, forgetting any trace before, on this thread.
pub fn start(targets: &[Target]) {
    RECORDS.with(|r| *r.borrow_mut() = targets.iter().map(|&target| Record::new(target)).collect());
    KEYS.with(|keys| *keys.borrow_mut() = KeysCame::default());
    ON.with(|on| on.set(true));
}

/// Stops the trace and returns what it recorded, a record for each target in the order given.
pub fn finish() -> Vec<Record> {
    ON.with(|on| on.set(false));
    KEYS.with(|keys| *keys.borrow_mut() = KeysCame::default());
    RECORDS.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

/// Reports whether a trace is being recorded on this thread.
pub fn is_on() -> bool {
    ON.with(Cell::get)
}

/// Runs `f` on what the interpretations have heard of the keys.
fn with_keys(f: impl FnOnce(&mut KeysCame)) {
    if is_on() {
        KEYS.with(|keys| f(&mut keys.borrow_mut()));
    }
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

/// Records what became of the hypotheses that a test of the listener state dropped at the slice, each with the reason,
/// and with the other reasons for which the same step would have dropped it, among those that `all` gives.
pub fn dropped<D: Copy + Into<Fate>>(
    pending: &Pending,
    moment: &Moment,
    left_out: &[(Stated, D)],
    all: impl Fn(&Stated) -> Vec<D>,
) {
    with_record(|record| {
        for (stated, why) in left_out {
            let Some((reading, now)) = followed(record, pending, moment, &stated.0) else { continue };
            let every: Vec<Fate> = all(stated).into_iter().map(D::into).collect();
            let fate = (*why).into();
            debug_assert_eq!(every.first(), Some(&fate));
            record.count(moment.index, (fate, reading, now), None, every[1..].to_vec());
        }
    });
}

/// Records each key that leaves the opening reading because notes of the slice lie outside its scale, with those notes.
pub fn opening_out(moment: &Moment, left_out: &[(Stated, OutOfOpening)]) {
    let by_scale = || left_out.iter().filter(|(_, why)| matches!(why, OutOfOpening::OutsideScale(_)));
    with_record(|record| {
        for ((_, (state, _)), _) in by_scale() {
            let (at, key) = (moment.index, state.play.established);
            if record.opening_out.iter().any(|(slice, out, _)| (*slice, *out) == (at, key)) {
                continue;
            }
            let mut outside: Vec<crate::pitch::Tpc> = Vec::new();
            for note in moment.slice().notes.iter().filter(|n| !key.is_scale_tone(n.tpc)) {
                if !outside.contains(&note.tpc) {
                    outside.push(note.tpc);
                }
            }
            record.opening_out.push((at, key, outside));
        }
    });
}

/// Records what was decided of the hypotheses proposed at the slice by their chords: each one left out, and whether the
/// notes fit no chord that any holds or could hear begin there, so that each goes on with the chord it held.
pub fn contradicted(pending: &Pending, moment: &Moment, decided: &ByEvidence) {
    with_record(|record| {
        if decided.kept.iter().any(|(_, why)| *why == Fits::NothingFits) {
            record.unfitted.push(moment.index);
        }
        for (h, why) in &decided.left_out {
            let Some((reading, now)) = followed(record, pending, moment, h) else { continue };
            let every = all_contradicting(pending, moment, h);
            debug_assert_eq!(every.first(), Some(why));
            let also = every.into_iter().skip(1).map(Fate::from).collect();
            let culprit = why.note.map(|note| Culprit::of(note, (moment.slices, moment.index)));
            record.count(moment.index, ((*why).into(), reading, now), culprit, also);
        }
    });
}

/// Records what holding by state did with the hypotheses stated at the slice: which were held for their state, which
/// carried beside one held as another answer, which kept as pasts; which held ones follow the moment's reading on; how the
/// keys stand in each; and how the reading's key stands in those that open the reading's chord at the slice.
pub fn held(
    pending: &Pending,
    moment: &Moment,
    stated: &Named,
    (held, merged): (&HeldAfter, &[(usize, MergedInto)]),
) {
    let kept: Vec<&Held> = held.iter().map(|(h, _)| h).collect();
    with_keys(|keys| keys.hold((pending, moment.index), stated, (&kept, merged)));
    with_record(|record| {
        let index = moment.index;
        if index <= record.target.at {
            note_standing(record, index, &kept);
        }
        let mut fates: Vec<(usize, Fate)> = held.iter().map(|(h, why)| (h.stated, (*why).into())).collect();
        fates.extend(merged.iter().map(|&(i, why)| (i, why.into())));
        fates.sort_unstable_by_key(|(i, _)| *i);
        for ((one, (_, named)), (_, fate)) in stated.iter().zip(fates) {
            let Some((reading, now)) = followed(record, pending, moment, &one.0) else { continue };
            record.count(index, (fate, reading, now), None, Vec::new());
            let opens = pending.segment(&one.0).heard.start as usize == index;
            if opens && index <= record.target.at {
                let tonic = record.target.reading.key.tonic;
                let stands = KEYS.with(|keys| keys.borrow().stands((pending, index), one, tonic));
                note_named(&mut record.keys, KeyNamed::new((index, &kept), one.1.0.play, *named, stands));
            }
        }
        record.pending_carriers = kept.iter().map(|h| carries(record, pending, moment, h)).collect();
        note_followed(record, (index, stated), &kept);
        record.pending_left = match index <= record.target.at {
            true => kept.iter().map(|h| left_at(record, pending, (index, stated), h)).collect(),
            false => Vec::new(),
        };
    });
}

/// Records how the reading's key stands among the hypotheses held at a slice up to the moment, and at the moment the keys
/// possible from the start.
fn note_standing(record: &mut Record, index: usize, held: &[&Held]) {
    let key = record.target.reading.key;
    let mut standing = Standing::default();
    for play in held.iter().map(|h| h.state.play) {
        standing.opening |= play.opening && play.established == key;
        standing.established |= !play.opening && play.established == key;
        standing.local |= play.locals.has_tonic(key.tonic);
    }
    if record.standing.last().map(|s| s.1) != Some(standing) {
        record.standing.push((index, standing));
    }
    if index == record.target.at {
        for play in held.iter().map(|h| h.state.play).filter(|play| play.opening) {
            if !record.possible_keys.contains(&play.established) {
                record.possible_keys.push(play.established);
            }
        }
    }
}

/// Records, at the first slice from the moment on where hypotheses held give the moment the reading, how its key stands in
/// them.
fn note_followed(record: &mut Record, (index, stated): (usize, &Named), all: &[&Held]) {
    if !record.followed.is_empty() {
        return;
    }
    let tonic = record.target.reading.key.tonic;
    let carriers = all.iter().enumerate().zip(&record.pending_carriers).filter(|(_, carries)| **carries);
    for ((place, held), _) in carriers {
        let (_, (_, named)) = &stated.as_slice()[held.stated];
        let stands = |keys: &KeysCame| keys.held(place).iter().find(|s| s.key.tonic == tonic).copied();
        let stands = KEYS.with(|keys| stands(&keys.borrow()));
        note_named(&mut record.followed, KeyNamed::new((index, all), held.state.play, *named, stands));
    }
}

fn note_named(all: &mut Vec<(KeyNamed, usize)>, named: KeyNamed) {
    match all.iter_mut().find(|(one, _)| *one == named) {
        Some((_, count)) => *count += 1,
        None => all.push((named, 1)),
    }
}

/// Where the reading's key last left, as a local key, the interpretations that lead to a hypothesis held at slice
/// `index`: there, where it was a local key of the state before and is not of the state after; else where it last
/// left those the hypothesis grew from, its own and the pasts merged into it, the latest of them.
fn left_at(
    record: &Record,
    pending: &Pending,
    (index, stated): (usize, &Named),
    held: &Held,
) -> Option<LeftAt> {
    let tonic = record.target.reading.key.tonic;
    let ((_, (after, before)), _) = &stated.as_slice()[held.stated];
    let after = after.play;
    let stands = after.locals.has_tonic(tonic) || after.established.tonic == tonic;
    if stands {
        return None;
    }
    if before.locals.has_tonic(tonic) {
        let is_replacing = |heard: &KeyHeard| {
            matches!(heard.event, KeyEvent::Sign(_))
                && heard.key.tonic != tonic
                && after.locals.has_tonic(heard.key.tonic)
        };
        let heard = |keys: &KeysCame| keys.events(&held.hypothesis).iter().copied().find(is_replacing);
        let sign = KEYS.with(|keys| heard(&keys.borrow()));
        let begins = pending.segment(&held.hypothesis).heard.start as usize == index;
        let lapses = begins
            && !is_own_chord(pending.segment(&held.hypothesis).heard.chord, record.target.reading.key)
            && before.locals.each().any(|(key, stage)| {
                key.is_some_and(|k| k.tonic == tonic) && stage == Tonicized::AtResolution
            });
        let why = match sign {
            Some(sign) => LocalLeft::Replaced(sign),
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
    with_keys(|keys| keys.store(stored));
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
pub fn proposed(moment: &Moment, chords: &[ProposedChord], readings: &Readings, rules: &RuleSet) {
    with_record(|record| {
        let (index, target) = (moment.index, record.target);
        if index < target.from || index > target.at {
            return;
        }
        let wanted = target.reading;
        let is_wanted = |r: &Reading| {
            r.chord == wanted.chord()
                && r.function.key == wanted.key
                && r.function.tonicized == wanted.tonicized
        };
        let by = chords.iter().find(|c| c.chord == wanted.chord()).map(|c| c.by);
        let admitted = readings.kept.iter().find(|(r, _)| is_wanted(r)).map(|(_, why)| *why);
        record.proposals.push(Proposal {
            slice: index,
            chord: by.is_some(),
            named: admitted.is_some() || readings.left_out.iter().any(|(r, _)| is_wanted(r)),
            admitted,
            by: by.map(|by| rules.chord.ids_of(by)).unwrap_or_default(),
            missed: rules.chord.unproposed(moment.slices, index, wanted.chord()),
        });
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

/// Returns the keys that `hypothesis`, stored at the slice before, holds once its last segment closes (`play`), each with
/// how it came to stand so.
pub fn keys_held(hypothesis: KeyHypothesisId, play: KeyPlay) -> KeysHeld {
    let stood = KEYS.with(|keys| keys.borrow().stored(hypothesis).to_vec());
    let of = |(key, stands): (Key, Stands)| {
        let found = stood.iter().find(|s| s.key == key && s.stands == stands).copied();
        found.unwrap_or(KeyStands { key, stands, came: None })
    };
    let all = keys_came::standing(&play).filter(|(_, stands)| *stands != Stands::AtCadence).map(of);
    KeysHeld { established: play.established, opening: play.opening, keys: all.collect() }
}

/// Forgets what was told of the keys before, as the state of an interpretation proposed is to be formed.
pub fn listen() {
    with_keys(KeysCame::listen);
}

/// Keeps what was told of the keys since `listen` as heard by the interpretation proposed.
pub fn keys_heard(pending: &Pending, moment: &Moment, h: &PendingKeyHypothesis) {
    with_keys(|keys| keys.heard_by(pending, moment, h));
}

/// Tells what the chord heard now does to `key` for a listener who holds the key `held`.
pub fn key_event(event: KeyEvent, key: Key, held: Key) {
    with_keys(|keys| keys.tell(event, key, held));
}

/// Records that the opening reading on `key` is settled at slice `at` with that of the key a sign settled.
pub fn settled_beside(at: usize, key: Key) {
    with_keys(|keys| keys.settle(at, key, Settle::OpeningTonic, None));
}

/// Records the keys that signs settled the opening reading on, as of slice `at`, each with how.
pub fn opening_settled(at: usize, keys: &[Key]) {
    with_record(|record| {
        for &key in keys {
            if !record.settled.iter().any(|(_, settled, _)| *settled == key) {
                let came = KEYS.with(|came| came.borrow().settled(at, key));
                record.settled.push((at, key, came));
            }
        }
    });
}

/// Records the keys that every history gives up at slice `at`, for the key in which the music goes on.
pub fn given_up(at: usize, left: &KeysLeft) {
    let given_up = || left.keys().iter().map(|key| GivenUp { at, key, to: left.to(), why: left.why() });
    with_keys(|keys| keys.give_up(given_up()));
    with_record(|record| record.given_up.extend(given_up()));
}

/// Records what the pool of the moment `now` decided of a reading in the reading's key and chord, as `hypothesis` gives it,
/// with every test of the pool that it fails.
pub fn offer_entry(
    now: usize,
    (hypothesis, label): (KeyHypothesisId, Label),
    failed: &[LeftOut],
    outcome: Outcome,
) {
    with_record(|record| {
        if now == record.target.at && record.target.holds_chord(&label) {
            let decided = outcome.err().map(|why| why.rule());
            let also = failed.iter().filter(|why| Some(why.rule()) != decided).copied().collect();
            let outcome = outcome.map(LetIn::Held).map_err(NotOffered::Pool);
            record.offer_entries.push(OfferEntry { hypothesis, label, outcome, answers: None, also });
        }
    });
}

/// Records which readings of the pool of the moment `now` the offering left out for a member of their chord that has not
/// sounded.
pub fn offer_lacks<'a>(
    now: usize,
    left_out: impl Iterator<Item = ((KeyHypothesisId, Label), Unheard)> + Clone + 'a,
) {
    with_record(|record| {
        if now != record.target.at {
            return;
        }
        for (reading, member) in left_out.clone() {
            let is_it =
                |entry: &&mut OfferEntry| (entry.hypothesis, entry.label) == reading && entry.outcome.is_ok();
            for entry in record.offer_entries.iter_mut().filter(is_it) {
                entry.outcome = Err(NotOffered::LacksMember(member));
            }
        }
    });
}

/// Records why the offering left out a reading of the moment `now`, offered from `hypothesis` first, beside the others of the
/// list.
pub fn offer_not_listed(now: usize, given: &Given, why: &NotOffered) {
    let (hypothesis, label) = (given.first(), given.label());
    let answers = match given.why() {
        LetIn::Answer { reading, .. } => Some(reading),
        LetIn::Held(_) => None,
    };
    with_record(|record| {
        if now != record.target.at || !record.target.holds_chord(&label) {
            return;
        }
        let outcome = Err(why.clone());
        record.offer_entries.retain(|entry| entry.label != label || entry.outcome.is_err());
        record.offer_entries.push(OfferEntry { hypothesis, label, outcome, answers, also: Vec::new() });
    });
}
