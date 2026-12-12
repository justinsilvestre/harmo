//! A count of what the listener-state search holds after each slice, printed with `HARMO_LISTENER_TRACE` set:
//! hypotheses, readings, chords, and how many states each part of the state keeps apart.
//!
//! Readings count as one the hypotheses that differ only in what the notes have not yet told apart or in the
//! answers of an open question (`reading`).

use super::merge::Held;
use super::opening::RuledOut;
use super::reading::reading_of;
use super::state::ListenerState;
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::pitch::pitch_class;
use crate::theory::key::Key;
use std::collections::HashSet;
use std::hash::Hash;

/// Prints the count for the slice, given how many hypotheses came to be held and what the opening ruled out.
pub fn report(pending: &Pending, moment: &Moment, held: &[Held], (proposed, ruled): (usize, RuledOut)) {
    if std::env::var_os("HARMO_LISTENER_TRACE").is_none() {
        return;
    }
    let states: Vec<&ListenerState> = held.iter().map(|h| &h.state).collect();
    let distinct =
        |part: &dyn Fn(&ListenerState) -> u64| states.iter().map(|s| part(s)).collect::<HashSet<_>>().len();
    let chord_hypotheses = held.iter().map(|h| h.hypothesis.reads).collect::<HashSet<_>>().len();
    let readings = held
        .iter()
        .filter_map(|h| reading_of(&h.state, &pending.segment(&h.hypothesis).heard))
        .collect::<HashSet<_>>()
        .len();
    let chord_states =
        distinct(&|s| hash(&(s.chord, s.members_heard, s.bass, s.basses, s.held_bass, s.listening)));
    let unresolved = states.iter().filter(|s| s.listening.unresolved().next().is_some()).count();
    let changes = states.iter().filter(|s| s.listening.change.is_some()).count();
    let pasts: usize = held.iter().map(|h| h.pasts.len()).sum();
    let set_hash = |part: &dyn Fn(&ListenerState) -> u64| {
        states.iter().map(|s| part(s)).collect::<HashSet<_>>().into_iter().fold(0u64, u64::wrapping_add)
    };
    let states_hash = set_hash(&|s| hash(s));
    let chord_states_hash =
        set_hash(&|s| hash(&(s.chord, s.members_heard, s.bass, s.basses, s.held_bass, s.listening)));
    eprintln!(
        "listener slice={} proposed={} held={} pasts={} readings={} chords={} chord_states={} unresolved={} \
         changes={} chord_hypotheses={} states_hash={:x} chord_states_hash={:x} \
         by_scale={} by_sign={} by_key={} undone={} key_digest={:016x} local={} both_ways={} \
         distinct: bass={} function={} keys={} expect={} \
         without: chord={} bass={} function={} keys={} expect={}",
        moment.index,
        proposed,
        held.len(),
        pasts,
        readings,
        distinct(&|s| hash(&(s.chord, s.members_heard))),
        chord_states,
        unresolved,
        changes,
        chord_hypotheses,
        states_hash,
        chord_states_hash,
        ruled.by_scale,
        ruled.by_sign,
        ruled.by_key,
        u8::from(ruled.undone),
        set_hash(&|s| hash(&(s.function, s.play))),
        both_ways(&states).0,
        both_ways(&states).1,
        distinct(&|s| hash(&(s.bass, s.basses, s.held_bass))),
        distinct(&|s| hash(&s.function)),
        distinct(&|s| hash(&s.play)),
        distinct(&|s| hash(&s.expectations)),
        distinct(&|s| hash(&(s.bass, s.basses, s.held_bass, s.function, s.play, s.expectations))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.function, s.play, s.expectations))),
        distinct(&|s| hash(&(
            s.chord,
            s.members_heard,
            s.bass,
            s.basses,
            s.held_bass,
            s.play,
            s.expectations
        ))),
        distinct(&|s| hash(&(
            s.chord,
            s.members_heard,
            s.bass,
            s.basses,
            s.held_bass,
            s.function,
            s.expectations
        ))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.bass, s.basses, s.held_bass, s.function, s.play))),
    );
    if std::env::var("HARMO_LISTENER_DUMP").is_ok_and(|v| v == moment.index.to_string()) {
        let mut lines: Vec<String> = states.iter().map(|s| format!("{s:?}")).collect();
        lines.sort();
        lines.dedup();
        lines.iter().for_each(|line| eprintln!("dump {line}"));
    }
    if std::env::var("HARMO_LISTENER_TRACE").is_ok_and(|v| v == "2") {
        print_keys(&states);
    }
    if std::env::var("HARMO_LISTENER_TRACE").is_ok_and(|v| v == "3") {
        print_chords(&states);
    }
}

/// Returns what makes a state's reading one: the pitch classes heard of its chord and its bass, and the keys in
/// play, all opening keys alike.
pub fn reading(state: &ListenerState) -> (Vec<u8>, u8, Option<impl Hash>) {
    let mut heard: Vec<u8> = state
        .chord
        .members()
        .enumerate()
        .filter(|(i, _)| state.members_heard & (1 << i) != 0)
        .map(|(_, member)| pitch_class(member))
        .collect();
    heard.sort_unstable();
    heard.dedup();
    let keys = (!state.play.opening).then_some((state.play.established, super::reading::local_of(state)));
    (heard, pitch_class(state.bass), keys)
}

fn hash(value: &impl Hash) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Prints how many states hold each set of keys in play, most first.
fn print_keys(states: &[&ListenerState]) {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for state in states {
        let play = state.play;
        let locals: Vec<String> = play.locals.keys().map(|key| key.name()).collect();
        let none = play.locals.may_be_none().then_some("-".to_string());
        let local = locals.into_iter().chain(none).collect::<Vec<_>>().join("|");
        let name =
            format!("{}{}/{}", if play.opening { "open:" } else { "" }, play.established.name(), local);
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|count| std::cmp::Reverse(count.1));
    let text: Vec<String> = counts.iter().take(25).map(|(name, n)| format!("{name}:{n}")).collect();
    eprintln!("  keys in play: {}", text.join(" "));
}

/// Prints how many states hold each chord, with its change in play and notes not yet resolved, most first.
fn print_chords(states: &[&ListenerState]) {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for state in states {
        let change = state.listening.change.map_or(String::new(), |c| format!("~{}", c.bass));
        let open = state.listening.unresolved().count();
        let name = format!("{:?}{:?}{}+{}", state.chord.quality, state.chord.root, change, open);
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|count| std::cmp::Reverse(count.1));
    let text: Vec<String> = counts.iter().take(25).map(|(name, n)| format!("{name}:{n}")).collect();
    eprintln!("  chords: {}", text.join(" "));
}

/// Counts the local keys in play, each with the key held around it, and how many of them some state hears as a
/// modulation and some as a tonicization.
fn both_ways(states: &[&ListenerState]) -> (usize, usize) {
    let mut ways: std::collections::HashMap<(Key, Key), (bool, bool)> = std::collections::HashMap::new();
    for state in states.iter().filter(|s| !s.play.opening) {
        for local in state.play.locals.keys() {
            let entry = ways.entry((state.play.established, local)).or_default();
            let named = state.function.key.tonic;
            entry.0 |= named == local.tonic;
            entry.1 |= named == state.play.established.tonic;
        }
    }
    (ways.len(), ways.values().filter(|(modulated, tonicized)| *modulated && *tonicized).count())
}
