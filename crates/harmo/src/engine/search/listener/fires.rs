//! Prints where the conditions of some decisions of docs/design/listener-state.md fire, with `HARMO_LISTENER_FIRES`
//! set, so that the judged sample of a decision can be drawn from those places alone (docs/measures.md, "Samples
//! of a change"). Each line reads `FIRE KIND START AT KEY`: the condition named KIND fired at time AT, in quarter
//! notes, on a reading of the chord that began at START, about the key KEY.
//!
//! A condition fires where, at the slice, it admits, rules out or keeps a reading that the engine without it would
//! treat otherwise. Where a trial setting puts back the alternative, the state of each hypothesis kept is worked out
//! again with that setting switched, and the condition fires where the two differ. Switching a setting is seen by
//! the whole process, so a run that prints these must analyse one piece on one thread (`RAYON_NUM_THREADS=1`).
//! Nothing here changes what the search holds.

use super::alternative::{self, Alternative};
use super::opening::Stated;
use super::state::{ListenerState, Memories};
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::memory::key::play::{Locals, Tonicized};
use crate::score::slicing::Slice;
use crate::theory::key::Key;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Reports whether the places where conditions fire are printed.
pub fn is_on() -> bool {
    traced().is_some()
}

/// The value of `HARMO_LISTENER_FIRES`, which names the trial settings of `SWITCHED` to switch, separated by commas.
fn traced() -> Option<&'static str> {
    static TRACED: OnceLock<Option<String>> = OnceLock::new();
    TRACED.get_or_init(|| std::env::var("HARMO_LISTENER_FIRES").ok()).as_deref()
}

/// Prints one place where a condition fired.
pub fn print(kind: &str, start: f64, at: f64, key: Option<Key>) {
    let key = key.map_or("-".to_string(), |key| key.name().replace(' ', "_"));
    eprintln!("FIRE {kind} {start} {at} {key}");
}

/// Prints one place where a condition on a chord fired, naming the chord by the pitch classes of its root and third
/// in place of a key, as `ROOT:THIRD`.
pub fn print_chord(kind: &str, at: f64, chord: crate::theory::chord::Chord) {
    let mut members = chord.members().map(crate::pitch::pitch_class);
    let (root, third) = (members.next().unwrap_or(0), members.next().unwrap_or(0));
    eprintln!("FIRE {kind} {at} {at} {root}:{third}");
}

/// Prints where the trial of decision 4's revision keeps the key of the first chord held at the slice (`opening`).
pub fn print_first(kind: &str, slice: &Slice, key: Key) {
    if is_on() {
        print(kind, slice.start, slice.start, Some(key));
    }
}

/// Prints where the test of a new chord's entry keeps a chord from entering that it let in before this round's two
/// conditions (`listener::chord`): `entry_restated`, where every note sounding belongs to the chord held and only the
/// bass moved among its members; `entry_line`, where the notes state no chord and the chord would not hold the line.
pub fn print_entry(kind: &str, at: f64) {
    if is_on() {
        print(kind, at, at, None);
    }
}

/// The trial settings whose conditions can be traced by working each state out again with the setting switched:
/// where the run has the setting on, it is switched off, and the other way round.
const SWITCHED: [(&str, Alternative); 6] = [
    ("diatonic_dominant", Alternative::DiatonicDominantSign),
    ("six_four_sign", Alternative::SixFourLasts),
    ("dominant_key", Alternative::DominantKeyLapses),
    ("local_cadence", Alternative::LocalCadenceUnderWay),
    ("local_within", Alternative::LocalWithin),
    ("local_within_relative", Alternative::LocalWithinRelative),
];

/// The settings of `SWITCHED` that fire only where the keys in play differ, not where only how far the music has
/// gone past an applied chord does.
const KEYS_ONLY: [Alternative; 3] =
    [Alternative::LocalCadenceUnderWay, Alternative::LocalWithin, Alternative::LocalWithinRelative];

/// Prints, for the hypotheses kept at the slice, the places where the local tonic of an applied chord or a tonic
/// six-four lapses (decisions 17 and 19), and where switching one of `SWITCHED` would leave another set of keys in
/// play.
pub fn report_kept(pending: &Pending, moment: &Moment, stated: &[Stated]) {
    if !is_on() {
        return;
    }
    let at = moment.slice().start;
    for (hypothesis, (state, before)) in stated {
        let segment = pending.segment(hypothesis);
        let start = moment.slices[segment.heard.start as usize].start;
        if segment.heard.start as usize == moment.index && !before.cadence_open {
            for key in lapsed(before.locals, state.play.locals) {
                print("lapse", start, at, Some(key));
            }
        }
        let named = traced().unwrap_or_default().split(',').collect::<Vec<_>>();
        for (kind, setting) in SWITCHED.into_iter().filter(|(kind, _)| named.contains(kind)) {
            let mut memories = Memories::new(moment.layers, moment.slices);
            let bits = alternative::bits();
            alternative::set(bits ^ setting as u64);
            let (other, _) = memories.state(pending, hypothesis);
            alternative::set(bits);
            if other.play.locals != state.play.locals {
                let mut changed = state.play.locals.keys().chain(other.play.locals.keys());
                let key = changed.find(|&key| has(state.play.locals, key) != has(other.play.locals, key));
                // The local keys' settings fire only where the keys in play differ, not their stages alone.
                if key.is_none() && KEYS_ONLY.contains(&setting) {
                    continue;
                }
                print(kind, start, at, key.or(state.play.locals.keys().next()));
            }
        }
    }
}

/// Returns the local tonics past their applied chord's resolution before the slice that are no longer possible.
fn lapsed(before: Locals, after: Locals) -> Vec<Key> {
    before
        .each()
        .filter(|&(_, stage)| {
            matches!(stage, Tonicized::AtResolution | Tonicized::AtTonic | Tonicized::AtPreDominant)
        })
        .filter_map(|(key, _)| key)
        .filter(|key| !after.has_tonic(key.tonic))
        .collect()
}

/// Reports whether the key is possible at any stage.
fn has(locals: Locals, key: Key) -> bool {
    locals.keys().any(|k| k == key)
}

/// Prints where a chord is named anew in a key that came into play while it sounded (decision 5): the hypotheses
/// added at the end of `stated`, `added` of them.
pub fn report_named_anew(pending: &Pending, moment: &Moment, stated: &[Stated], added: usize) {
    if !is_on() {
        return;
    }
    for (hypothesis, _) in &stated[stated.len() - added..] {
        let start = moment.slices[pending.segment(hypothesis).heard.start as usize].start;
        print("named_anew", start, moment.slice().start, Some(hypothesis.unit.key));
    }
}

/// Prints where histories whose states differ only in their local tonic are held as one, with the local tonics as one
/// set (decision 18): each state held for which the hypotheses stated hold more than one set of local tonics.
pub fn report_key_set(pending: &Pending, moment: &Moment, stated: &[Stated]) {
    if !is_on() || !super::merge::is_key_set() {
        return;
    }
    let mut sets: HashMap<ListenerState, (Vec<Locals>, f64)> = HashMap::new();
    for (hypothesis, (state, _)) in stated {
        let start = moment.slices[pending.segment(hypothesis).heard.start as usize].start;
        let entry = sets.entry(super::merge::identity(state)).or_insert((Vec::new(), start));
        if !entry.0.contains(&state.play.locals) {
            entry.0.push(state.play.locals);
        }
    }
    for (locals, start) in sets.into_values().filter(|(locals, _)| locals.len() > 1) {
        let union = locals.iter().fold(Locals::none(), |all, one| all.union(*one));
        for key in union.keys() {
            print("key_set", start, moment.slice().start, Some(key));
        }
    }
}
