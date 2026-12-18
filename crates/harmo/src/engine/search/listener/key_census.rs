//! A count of why the states held after each slice hold the keys they do, printed with `HARMO_LISTENER_KEYS` set:
//! how many states differ only in their keys, how many hold an opening reading no sign has settled, how many hold a
//! local tonic and by which sign it came into play and how long ago, and how many states would remain if each kind
//! were held as one reading.
//!
//! It is for diagnosis, and reads the search's history without changing it.

use super::merge::Held;
use super::state::ListenerState;
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::memory::key::play::{KeysNow, Locals, Tonicized};
use crate::rules::key::in_play::{Heard, Sign};
use crate::score::slicing::Slice;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Where and by what a hypothesis's local tonic came into play: the slice, and the sign, `None` where no sign of
/// `rules::key::in_play` brought it in (a third key replacing, or a change of mode).
type Entry = Option<(usize, Option<&'static str>)>;

thread_local! {
    static MEMO: RefCell<(usize, HashMap<u32, Entry>)> = RefCell::new((0, HashMap::new()));
}

/// Prints the count for the slice.
pub fn report(pending: &Pending, moment: &Moment, held: &[Held]) {
    if std::env::var_os("HARMO_LISTENER_KEYS").is_none() {
        return;
    }
    let layers_id = (std::ptr::from_ref(moment.layers) as usize)
        ^ (moment.slices.as_ptr() as usize).rotate_left(17)
        ^ moment.slices.len();
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.0 != layers_id || moment.index == 0 {
            *memo = (layers_id, HashMap::new());
        }
        let entries: Vec<Entry> = held.iter().map(|h| entry_now(pending, moment, h, &mut memo.1)).collect();
        print(moment, held, &entries);
    });
}

fn print(moment: &Moment, held: &[Held], entries: &[Entry]) {
    let states: Vec<&ListenerState> = held.iter().map(|h| &h.state).collect();
    let distinct = |part: &dyn Fn(usize, &ListenerState) -> u64| {
        states.iter().enumerate().map(|(i, s)| part(i, s)).collect::<HashSet<_>>().len()
    };
    let core = |s: &ListenerState| {
        hash(&(s.chord, s.members_heard, s.bass, s.basses, s.held_bass, s.listening, s.expectations))
    };
    let is_applied = |i: usize| matches!(entries[i], Some((_, Some("Applied"))));
    let is_tonicizing =
        |i: usize| matches!(entries[i], Some((_, Some("Applied" | "DomTonicForeign" | "DomTonicDiatonic"))));
    let opening = states.iter().filter(|s| s.play.opening).count();
    let opening_keys =
        states.iter().filter(|s| s.play.opening).map(|s| s.play.established).collect::<HashSet<_>>();
    let mut by_sign: HashMap<String, usize> = HashMap::new();
    let mut ages: HashMap<String, Vec<f64>> = HashMap::new();
    let now = moment.slices[moment.index].start;
    for (i, s) in states.iter().enumerate() {
        let Some(_) = s.play.in_play() else { continue };
        let (name, age) = match entries[i] {
            Some((at, sign)) => {
                let lasting = match s.play.locals.each().next().map_or(Tonicized::No, |(_, t)| t) {
                    Tonicized::No => "",
                    _ => "-lapsing",
                };
                let name = format!("{}{lasting}", sign.unwrap_or("other"));
                (name, now - moment.slices.get(at).map_or(now, |s| s.start))
            }
            None => ("unknown".to_string(), 0.0),
        };
        *by_sign.entry(name.clone()).or_default() += 1;
        ages.entry(name).or_default().push(age);
    }
    // States if the opening reading were one: the keys and the key named left out while it holds.
    let merged_opening = distinct(&|_, s| match s.play.opening {
        true => hash(&(core(s), s.function.category)),
        false => hash(s),
    });
    // States if a local tonic brought in by an applied chord were one reading with the key held: "K, possibly X".
    let local_merged = |i: usize, s: &ListenerState| {
        let mut s = *s;
        if is_applied(i) {
            let local = s.play.in_play().map(|k| k.tonic);
            s.play.locals = Locals::none();
            s.play.cadence_open = false;
            if Some(s.function.key.tonic) == local {
                s.function.key = s.play.established;
            }
        }
        s
    };
    let merged_applied = distinct(&|i, s| hash(&local_merged(i, s)));
    let merged_both = distinct(&|i, s| {
        let s = local_merged(i, s);
        match s.play.opening {
            true => hash(&(core(&s), s.function.category)),
            false => hash(&s),
        }
    });
    let mut signs: Vec<_> = by_sign.into_iter().collect();
    signs.sort();
    let signs: Vec<String> = signs
        .iter()
        .map(|(name, n)| {
            let a = &ages[name];
            let mean = a.iter().sum::<f64>() / a.len() as f64;
            let max = a.iter().cloned().fold(0.0, f64::max);
            format!("{name}:{n}:{mean:.1}:{max:.0}")
        })
        .collect();
    let established =
        states.iter().filter(|s| !s.play.opening).map(|s| s.play.established.tonic).collect::<HashSet<_>>();
    let locals = states.iter().flat_map(|s| s.play.locals.keys().map(|k| k.tonic)).collect::<HashSet<_>>();
    let named = states.iter().map(|s| s.function.key).collect::<HashSet<_>>();
    eprintln!(
        "keys slice={} held={} cores={} opening={} opening_keys={} established={} locals={} named={} \
         cad_open={} by_sign={} merged_opening={} merged_applied={} merged_both={} \
         without_keys={} without_function={} without_function_keys={} \
         without_awaited={} awaited_goal={} by_tonic={} established_modes={} awaited_kinds={} \
         local_set={} local_set_answers={} tonicized_set={} tonicized_set_answers={}",
        moment.index,
        states.len(),
        distinct(&|_, s| core(s)),
        opening,
        opening_keys.len(),
        established.len(),
        locals.len(),
        named.len(),
        states.iter().filter(|s| s.play.cadence_open).count(),
        signs.join(","),
        merged_opening,
        merged_applied,
        merged_both,
        distinct(&|_, s| hash(&(core(s), s.function, s.awaited))),
        distinct(&|_, s| hash(&(core(s), s.play, s.awaited))),
        distinct(&|_, s| hash(&(core(s), s.function.category))),
        distinct(&|_, s| hash(&ListenerState { awaited: None, ..*s })),
        distinct(&|_, s| {
            hash(&(ListenerState { awaited: None, ..*s }, s.awaited.map(|lead| (lead.goal, lead.cadential))))
        }),
        distinct(&|_, s| hash(&(by_tonic(s), s.function, s.awaited))),
        states.iter().filter(|s| !s.play.opening).map(|s| s.play.established).collect::<HashSet<_>>().len(),
        states.iter().filter_map(|s| s.awaited).collect::<HashSet<_>>().len(),
        distinct(&|_, s| hash(&local_set(s))),
        distinct(&|_, s| hash(&(local_set(s).0, local_set(s).1.play, local_set(s).1.awaited))),
        distinct(&|i, s| hash(&tonicized_set(s, is_tonicizing(i)))),
        distinct(&|i, s| {
            let (core, state) = tonicized_set(s, is_tonicizing(i));
            hash(&(core, state.play, state.awaited))
        }),
    );
}

/// Returns where the held hypothesis's local tonic came into play.
fn entry_now(pending: &Pending, moment: &Moment, held: &Held, memo: &mut HashMap<u32, Entry>) -> Entry {
    let local = held.state.play.in_play()?;
    let parent = held.hypothesis.parent;
    let layers = moment.layers;
    if parent != KeyHypothesisId::NONE
        && let Some(before) = layers.key_memory.keys_now(parent)
        && before.play.in_play().is_some_and(|k| k.tonic == local.tonic)
    {
        return entry_of((layers, moment.slices), parent, moment.index - 1, memo);
    }
    let before = (parent != KeyHypothesisId::NONE).then(|| layers.key_memory.keys_now(parent)).flatten();
    let segment = pending.segment(&held.hypothesis);
    Some((moment.index, sign_at(&segment, before, held.state.keys_now(), moment.slices, local.tonic)))
}

/// Returns where the local tonic of committed hypothesis `id`, at slice `at`, came into play.
fn entry_of(
    (layers, slices): (&Layers, &[Slice]),
    id: KeyHypothesisId,
    at: usize,
    memo: &mut HashMap<u32, Entry>,
) -> Entry {
    let mut chain = Vec::new();
    let (mut id, mut at) = (id, at);
    let found = loop {
        if let Some(&entry) = memo.get(&id.0) {
            break entry;
        }
        let now = layers.key_memory.keys_now(id);
        let Some(local) = now.and_then(|n| n.play.in_play()) else { break None };
        let parent = layers.key.get(id).parent;
        let before = (parent != KeyHypothesisId::NONE).then(|| layers.key_memory.keys_now(parent)).flatten();
        if at > 0 && before.is_some_and(|b| b.play.in_play().is_some_and(|k| k.tonic == local.tonic)) {
            chain.push(id);
            (id, at) = (parent, at - 1);
            continue;
        }
        let segment = layers.segment(id);
        let sign = now.and_then(|now| sign_at(&segment, before, now, slices, local.tonic));
        let entry = Some((at, sign));
        memo.insert(id.0, entry);
        break entry;
    };
    for id in chain {
        memo.insert(id.0, found);
    }
    found
}

/// Returns the sign that brings in the key on `tonic` as the segment is heard after the keys `before`.
fn sign_at(
    segment: &crate::engine::model::KeySegment,
    before: Option<KeysNow>,
    now: KeysNow,
    slices: &[Slice],
    tonic: crate::pitch::Tpc,
) -> Option<&'static str> {
    let before = before?;
    let heard = Heard {
        chord: segment.heard.chord,
        members: segment.heard.members_heard,
        bass: segment.heard.bass_tpc(),
        slices,
        index: segment.heard.start as usize,
    };
    let play = before.play;
    let held = match play.opening {
        true => play.established,
        false => crate::rules::key::mode::as_sounding(play.established, slices, heard.index),
    };
    crate::rules::key::in_play::sign_in_mode((play.established, held), play.in_play(), now.awaited, &heard)
        .filter(|(key, _)| key.tonic == tonic)
        .map(|(key, sign)| label(sign, key, play.established, now.awaited))
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Names the sign, telling apart a key's tonic after its dominant by whether the dominant is diatonic in the key
/// held, and whether the key is the relative major of a minor key held.
fn label(
    sign: Sign,
    key: crate::theory::key::Key,
    held: crate::theory::key::Key,
    lead: Option<crate::rules::key::in_play::Lead>,
) -> &'static str {
    use crate::theory::key::{Key, Mode};
    match sign {
        Sign::Applied => "Applied",
        Sign::TonicSixFour => "TonicSixFour",
        Sign::Direct => "Direct",
        Sign::RelativeDominant => "RelativeDominant",
        Sign::Subtonic => "Subtonic",
        Sign::AugmentedSixth => "AugmentedSixth",
        Sign::LoweredSeventh => "LoweredSeventh",
        Sign::TonicAfterDominant => {
            let relative = held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major);
            let diatonic = lead.is_some_and(|l| held.is_scale_tone(l.root) && held.is_scale_tone(l.goal + 5));
            match (relative, diatonic) {
                (true, _) => "DomTonicRelative",
                (false, true) => "DomTonicDiatonic",
                (false, false) => "DomTonicForeign",
            }
        }
    }
}

/// Returns the state with its keys compared by tonic alone, the mode of each left out.
fn by_tonic(state: &ListenerState) -> u64 {
    let play = state.play;
    let locals: Vec<_> = play.locals.each().map(|(key, t)| (key.map(|key| key.tonic), t)).collect();
    let tonics = (play.established.tonic, locals, play.opening, play.cadence_open);
    let core = (state.chord, state.members_heard, state.bass, state.basses, state.held_bass, state.listening);
    hash(&(core, state.expectations, tonics, play.lead))
}

/// Returns the state with its local tonics held as a set shared by the histories that otherwise hold the same
/// state: the local tonic and how far it has gone past its applied chord left out, the home key and an open cadence
/// kept. With it, the chord part of the state alone, for the count with the open answers held as a set too.
fn local_set(state: &ListenerState) -> (u64, ListenerState) {
    let mut state = *state;
    state.play.locals = Locals::none();
    let core = (state.chord, state.members_heard, state.bass, state.basses, state.held_bass, state.listening);
    (hash(&(core, state.expectations)), state)
}

/// Returns `local_set` where the local tonic came in by tonicizing a chord (an applied chord, or a tonic after its
/// dominant other than a minor key's relative major), and the state with its local tonic kept otherwise.
fn tonicized_set(state: &ListenerState, tonicizing: bool) -> (u64, ListenerState) {
    let (core, merged) = local_set(state);
    match tonicizing {
        true => (core, merged),
        false => (core, *state),
    }
}
