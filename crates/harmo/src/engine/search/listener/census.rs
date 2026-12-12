//! A count of what the listener-state search holds after each slice, printed with `HARMO_LISTENER_TRACE` set:
//! hypotheses, readings, chords, and how many states each part of the state keeps apart.
//!
//! Readings count as one the hypotheses that differ only in what the notes have not yet told apart or in the
//! answers of an open question: chords with the same members heard, as pitch classes, over the same bass; the
//! keys of the opening reading; a local tonic heard as modulated to or tonicized.

use super::merge::Held;
use super::opening::RuledOut;
use super::state::ListenerState;
use crate::engine::moment::Moment;
use crate::pitch::pitch_class;
use std::collections::HashSet;
use std::hash::Hash;

/// Prints the count for the slice, given how many hypotheses came to be held and what the opening ruled out.
pub fn report(moment: &Moment, held: &[Held], (proposed, ruled): (usize, RuledOut)) {
    if std::env::var_os("HARMO_LISTENER_TRACE").is_none() {
        return;
    }
    let states: Vec<&ListenerState> = held.iter().map(|h| &h.state).collect();
    let distinct =
        |part: &dyn Fn(&ListenerState) -> u64| states.iter().map(|s| part(s)).collect::<HashSet<_>>().len();
    let chord_hypotheses = held.iter().map(|h| h.hypothesis.reads).collect::<HashSet<_>>().len();
    let pasts: usize = held.iter().map(|h| h.pasts.len()).sum();
    eprintln!(
        "listener slice={} proposed={} held={} pasts={} readings={} chords={} chord_hypotheses={} \
         by_scale={} by_sign={} undone={} distinct: bass={} function={} keys={} expect={} \
         without: chord={} bass={} function={} keys={} expect={}",
        moment.index,
        proposed,
        held.len(),
        pasts,
        distinct(&|s| hash(&reading(s))),
        distinct(&|s| hash(&(s.chord, s.members_heard))),
        chord_hypotheses,
        ruled.by_scale,
        ruled.by_sign,
        u8::from(ruled.undone),
        distinct(&|s| hash(&(s.bass, s.held_bass))),
        distinct(&|s| hash(&s.function)),
        distinct(&|s| hash(&s.play)),
        distinct(&|s| hash(&s.expectations)),
        distinct(&|s| hash(&(s.bass, s.held_bass, s.function, s.play, s.expectations))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.function, s.play, s.expectations))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.bass, s.held_bass, s.play, s.expectations))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.bass, s.held_bass, s.function, s.expectations))),
        distinct(&|s| hash(&(s.chord, s.members_heard, s.bass, s.held_bass, s.function, s.play))),
    );
    if std::env::var("HARMO_LISTENER_TRACE").is_ok_and(|v| v == "2") {
        print_keys(&states);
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
    let play = state.play;
    let keys = (!play.opening).then_some((play.established, play.in_play));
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
        let local = play.in_play.map_or("-".to_string(), |key| key.name());
        let name =
            format!("{}{}/{}", if play.opening { "open:" } else { "" }, play.established.name(), local);
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|count| std::cmp::Reverse(count.1));
    let text: Vec<String> = counts.iter().take(25).map(|(name, n)| format!("{name}:{n}")).collect();
    eprintln!("  keys in play: {}", text.join(" "));
}
