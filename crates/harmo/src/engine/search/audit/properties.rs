//! Checks of the listener-state search's design (docs/design/listener-state.md) on the record of what it held
//! (`Config::record_holding`) and the layers it stored. Each returns the cases that break its property, each
//! naming the slice and what broke it; none means the property holds. The tests of the harmo crate run them on
//! constructed progressions and those of harmo-bench on real pieces.

use super::listener::{ListenerRecord, StatedRecord};
use super::{Outcome, SliceAudit};
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::search::Analysis;
use crate::engine::search::listener::census::reading;
use crate::engine::search::listener::state::ListenerState;
use crate::rules::chord::contradiction::points_to_new_chord;
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::opening::holds_notes;
use crate::rules::key::sign::sign_of;
use crate::score::slicing::Slice;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, all_keys};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// How far a recorded deficit may exceed the difference of scores it stands for.
const DEFICIT_TOLERANCE: f32 = 1e-3;

/// Property 1, readings enter only by events: every segment stored that opens a new chord does so where the
/// notes point away from the chord before it, and every segment in a key other than the one its history held
/// opens at a sign of that key, at the music going on in the key before a key in play, or, at the first slice,
/// in a key whose scale holds the notes (unless the scale test was set aside there).
pub fn readings_without_event(analysis: &Analysis, slices: &[Slice]) -> Vec<String> {
    let layers = &analysis.layers;
    let mut found = Vec::new();
    for (slice, ranking) in layers.key.rankings().enumerate() {
        let undone =
            analysis.holding.get(slice).and_then(|a| a.listener.as_ref()).is_some_and(|r| r.ruled.undone);
        for id in (0..ranking.len()).map(|position| ranking.get(position)) {
            let hypothesis = layers.key.get(id);
            if hypothesis.parent != hypothesis.previous {
                continue;
            }
            found.extend(entry_without_event(layers, slices, (slice, id), undone));
        }
    }
    found
}

/// Describes what a segment opened by `id` at `slice` enters without, if anything.
fn entry_without_event(
    layers: &Layers,
    slices: &[Slice],
    (slice, id): (usize, KeyHypothesisId),
    undone: bool,
) -> Option<String> {
    let segment = layers.segment(id);
    let parent = layers.key.get(id).parent;
    let reading = segment.reading();
    let (key, name) = (reading.function.key, describe(&segment));
    if parent == KeyHypothesisId::NONE {
        let fits = undone || holds_notes(key, &slices[slice]);
        return (!fits)
            .then(|| format!("slice {slice}: {name} opens the piece in a key whose scale lacks a note"));
    }
    let before = layers.segment(parent);
    let is_new = before.heard.chord != segment.heard.chord;
    if is_new && !points_to_new_chord(slices, slice, before.heard.chord) {
        return Some(format!(
            "slice {slice}: {name} enters after {} with nothing pointing away",
            describe(&before)
        ));
    }
    if let Some(note) = altered_member(segment.heard.chord, &slices[slice]).filter(|_| is_new) {
        return Some(format!("slice {slice}: {name} enters where its member sounds altered, as {note}"));
    }
    let memory = layers.key_memory.get(parent).after(&before, slices);
    let held = memory.held.key;
    let bass = segment.heard.bass_tpc();
    let signed = sign_of(Some(held), Some(before.reading()), (&reading, bass), (slices, slice)).is_some();
    let entered = key == held || signed || memory.play.holds(key);
    (!entered)
        .then(|| format!("slice {slice}: {name} enters from {} with no sign of {}", held.name(), key.name()))
}

/// Returns a note of the slice that sounds a member of the chord altered: the same letter with another
/// accidental, as F sharp against a D minor chord (docs/design/listener-state.md, "Four states of a reading").
fn altered_member(chord: crate::theory::chord::Chord, slice: &Slice) -> Option<String> {
    let altered = |tpc: crate::pitch::Tpc| chord.members().any(|m| m != tpc && (m - tpc).rem_euclid(7) == 0);
    slice.notes.iter().find(|note| altered(note.tpc)).map(|note| crate::pitch::tpc_name(note.tpc))
}

/// Property 1, a key in play: a local tonic comes into play, in a state held, only by a chord read in it, in either
/// mode, or by its tonic triad, however read (whose signs `memory::key::play` tests), or by a chord with a note
/// outside the key established,
/// the accidental that "create[s] a leading tone to the root of the chord being tonicized" (Kostka, Payne and
/// Almén 2023, p. 256).
pub fn local_tonics_without_event(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        for stated in record.held.iter().map(|&at| &record.stated[at]) {
            let (state, before) = (&stated.state, stated.play_before);
            let is_new = |local: &Key| before.in_play.is_none_or(|k| k.tonic != local.tonic);
            let Some(local) = state.play.in_play.filter(is_new) else { continue };
            let established = state.play.established;
            let read_in_it = state.function.key.tonic == local.tonic || is_tonic_triad(state, local);
            if !read_in_it && is_diatonic(state.chord, established) {
                found.push(format!(
                    "slice {slice}: {local} comes into play within {} by {}, with no note outside {}",
                    established.name(),
                    describe_state(state),
                    established.name(),
                    local = local.name(),
                ));
            }
        }
    }
    found
}

/// Property 2, first part: no two hypotheses held after a slice leave the same state.
pub fn states_held_twice(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let mut seen: HashMap<&ListenerState, usize> = HashMap::new();
        for &at in &record.held {
            let state = &record.stated[at].state;
            if let Some(first) = seen.insert(state, at) {
                found.push(format!("slice {slice}: hypotheses {first} and {at} held for {state:?}"));
            }
        }
    }
    found
}

/// Property 2, second part: every hypothesis merged into one held for its state, on an extension or where a
/// segment opens, is recorded among the pasts of the hypothesis stored for it, with how far below it scored;
/// so are the histories merged into it where its own segment opened, with that deficit added, and those merged
/// where the segment of the one held opened. A history may stand higher than that, where it was merged in by
/// another way as well. Only those within the margin at which the search records merged hearings are checked,
/// since one further below can never be offered and is not recorded.
pub fn pasts_not_kept(holding: &[SliceAudit], layers: &Layers) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let held: HashMap<&ListenerState, usize> =
            record.held.iter().enumerate().map(|(i, &at)| (&record.stated[at].state, i)).collect();
        for (i, &at) in record.held.iter().enumerate().take(record.stored.len()) {
            let pasts = crate::engine::merged::MergedHearings::into(&layers.merged, record.stored[i]);
            let own = &record.stated[at];
            for merged in &own.opening_merged {
                if !has_past(pasts, merged.hypothesis, merged.deficit, layers.merged.margin) {
                    found
                        .push(format!("slice {slice}: {:?} merged where the segment opened is lost", merged));
                }
            }
        }
        let held_at: HashSet<usize> = record.held.iter().copied().collect();
        for (_, stated) in record.stated.iter().enumerate().filter(|(at, _)| !held_at.contains(at)) {
            let Some(&i) = held.get(&stated.state) else {
                found.push(format!(
                    "slice {slice}: {} merged into no hypothesis held",
                    describe_stated(stated)
                ));
                continue;
            };
            found.extend(merge_kept(record, (slice, i), stated, layers));
        }
    }
    found
}

/// Property 2, a past that cannot be recorded: no hypothesis merged into one held for its state grew from the
/// same hypothesis at the slice before, since a past is recorded by the hypothesis it grew from, and what told
/// the two apart there (such as one beginning its chord again where the other extends it) would be lost.
pub fn pasts_shared(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let held: HashMap<&ListenerState, usize> =
            record.held.iter().map(|&at| (&record.stated[at].state, at)).collect();
        let held_at: HashSet<usize> = record.held.iter().copied().collect();
        for (_, stated) in record.stated.iter().enumerate().filter(|(at, _)| !held_at.contains(at)) {
            let Some(&at) = held.get(&stated.state) else { continue };
            let kept = &record.stated[at];
            if stated.parent != KeyHypothesisId::NONE && stated.parent == kept.parent {
                found.push(format!(
                    "slice {slice}: {} has the same past as the one held ({}), so how it differs is lost",
                    describe_stated(stated),
                    describe_stated(kept)
                ));
            }
        }
    }
    found
}

/// Describes what of one merged hypothesis's pasts is not among those of the one held for its state.
fn merge_kept(
    record: &ListenerRecord,
    (slice, i): (usize, usize),
    stated: &StatedRecord,
    layers: &Layers,
) -> Vec<String> {
    let Some(&stored) = record.stored.get(i) else { return Vec::new() };
    let held = &record.stated[record.held[i]];
    let pasts = crate::engine::merged::MergedHearings::into(&layers.merged, stored);
    let what = describe_stated(stated);
    let mut found = Vec::new();
    if stated.parent != KeyHypothesisId::NONE
        && stated.parent != held.parent
        && !has_past(pasts, stated.parent, held.score - stated.score, layers.merged.margin)
    {
        found.push(format!("slice {slice}: {what} is not among the pasts of hypothesis {}", stored.0));
    }
    for merged in &stated.opening_merged {
        if !has_past(
            pasts,
            merged.hypothesis,
            held.score - stated.score + merged.deficit,
            layers.merged.margin,
        ) {
            found.push(format!(
                "slice {slice}: hypothesis {} merged where {what} opened is lost with it",
                merged.hypothesis.0
            ));
        }
    }
    found
}

fn has_past(
    pasts: &[crate::engine::merged::Merged],
    hypothesis: KeyHypothesisId,
    deficit: f32,
    margin: f32,
) -> bool {
    deficit > margin
        || pasts
            .iter()
            .any(|past| past.hypothesis == hypothesis && past.deficit <= deficit + DEFICIT_TOLERANCE)
}

/// Property 3, a key in play: wherever a state held has a local tonic X in play within the key established K,
/// the same reading (the chord's pitch classes heard, its bass and the keys in play) is held both as modulated
/// to X and as tonicized within K, wherever the vocabulary names the chord in that key. Where an answer is
/// missing, says under which keys in play it is held instead, if any.
pub fn local_tonics_held_one_way(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let states: Vec<&ListenerState> = record.held.iter().map(|&at| &record.stated[at].state).collect();
        let mut readings: HashMap<u64, Vec<Key>> = HashMap::new();
        for state in &states {
            readings.entry(hash(&reading(state))).or_default().push(state.function.key);
        }
        for state in states.iter().filter(|s| !s.play.opening) {
            let Some(local) = state.play.in_play else { continue };
            let keys = &readings[&hash(&reading(state))];
            let established = state.play.established;
            for (answer, key) in [("modulated to", local), ("tonicized within", established)] {
                if keys.contains(&key) || interpret(key, state.chord).is_empty() {
                    continue;
                }
                let apart: Vec<String> = states
                    .iter()
                    .filter(|s| s.function.key == key && same_chord(s, state))
                    .map(|s| describe_play(s))
                    .collect();
                found.push(format!(
                    "slice {slice}: {} with {} in play within {}: not held {answer} {}{}",
                    describe_chord(state),
                    local.name(),
                    established.name(),
                    key.name(),
                    if apart.is_empty() {
                        String::new()
                    } else {
                        format!(", held under keys {}", apart.join(", "))
                    }
                ));
            }
        }
    }
    found
}

/// Property 3, the opening key: at every slice where no sign has settled a key, every key whose scale holds the
/// notes heard so far is held, as one opening reading. Notes of a slice where the scale test was set aside are
/// not counted.
pub fn opening_keys_missing(holding: &[SliceAudit], slices: &[Slice]) -> Vec<String> {
    let mut found = Vec::new();
    let mut keys: Vec<Key> = all_keys().to_vec();
    for (slice, record) in records(holding) {
        if !record.ruled.undone {
            keys.retain(|&key| holds_notes(key, &slices[slice]));
        }
        let states: Vec<&ListenerState> = record.held.iter().map(|&at| &record.stated[at].state).collect();
        if states.is_empty() || !states.iter().all(|s| s.play.opening) {
            break;
        }
        let held: HashSet<Key> = states.iter().map(|s| s.play.established).collect();
        let missing: Vec<String> = keys.iter().filter(|k| !held.contains(k)).map(|k| k.name()).collect();
        if !missing.is_empty() {
            found.push(format!("slice {slice}: opening reading not held in {}", missing.join(", ")));
        }
    }
    found
}

/// Property 4: nothing proposed leaves but by a named contradiction, a sharpening, a named test of entry, or a
/// merge into a hypothesis held for the same state; the safety stop never fires. Lists, per outcome that breaks
/// this, how often it came about and its first cases.
pub fn dropped_without_contradiction(analysis: &Analysis) -> Vec<String> {
    let mut totals: BTreeMap<Outcome, usize> = BTreeMap::new();
    for (outcome, count) in analysis.holding.iter().flat_map(|audit| &audit.outcomes) {
        *totals.entry(*outcome).or_default() += count;
    }
    let mut found: Vec<String> = analysis
        .safety_stops
        .iter()
        .map(|stop| format!("slice {}: the safety stop fired at {} held", stop.slice, stop.held))
        .collect();
    for (outcome, count) in totals.iter().filter(|(outcome, _)| outcome.breaks_design()) {
        found.push(format!("{outcome:?}: {count}"));
        let name = format!(": {outcome:?}: ");
        let cases =
            analysis.holding.iter().flat_map(|audit| &audit.described).filter(|line| line.contains(&name));
        found.extend(cases.take(3).map(|line| format!("  {line}")));
    }
    found
}

/// Property 5: the states held after each slice, as sorted fingerprints, for comparing runs.
pub fn states_held(holding: &[SliceAudit]) -> Vec<Vec<u64>> {
    let of = |record: &ListenerRecord| {
        let mut states: Vec<u64> = record.held.iter().map(|&at| hash(&record.stated[at].state)).collect();
        states.sort_unstable();
        states
    };
    holding.iter().map(|audit| audit.listener.as_ref().map(of).unwrap_or_default()).collect()
}

/// Describes where two runs first hold different sets of states, and at how many slices they differ, giving a
/// state held in one run and not the other.
pub fn states_differ(base: &[SliceAudit], changed: &[SliceAudit]) -> Option<String> {
    let (a, b) = (states_held(base), states_held(changed));
    let slices: Vec<usize> = (0..a.len().max(b.len())).filter(|&s| a.get(s) != b.get(s)).collect();
    let first = *slices.first()?;
    let state_of = |holding: &[SliceAudit], print: u64| {
        let record = holding.get(first)?.listener.as_ref()?;
        record.held.iter().map(|&at| record.stated[at].state).find(|s| hash(s) == print)
    };
    let (sa, sb) = (a.get(first).cloned().unwrap_or_default(), b.get(first).cloned().unwrap_or_default());
    let only_base = sa.iter().find(|p| !sb.contains(p)).and_then(|&p| state_of(base, p));
    let only_changed = sb.iter().find(|p| !sa.contains(p)).and_then(|&p| state_of(changed, p));
    Some(format!(
        "{} slices differ, first {first}: {} states against {}; only before, e.g. {}; only after, e.g. {}",
        slices.len(),
        sa.len(),
        sb.len(),
        only_base.map_or("none".into(), |s| describe_state(&s)),
        only_changed.map_or("none".into(), |s| describe_state(&s)),
    ))
}

fn records(holding: &[SliceAudit]) -> impl Iterator<Item = (usize, &ListenerRecord)> {
    holding.iter().filter_map(|audit| Some((audit.slice, audit.listener.as_ref()?)))
}

/// Reports whether the state's chord is the key's tonic triad, in either mode.
fn is_tonic_triad(state: &ListenerState, key: Key) -> bool {
    use crate::theory::chord::Quality;
    state.chord.root == key.tonic && matches!(state.chord.quality, Quality::Major | Quality::Minor)
}

fn same_chord(a: &ListenerState, b: &ListenerState) -> bool {
    (a.chord, a.members_heard, a.bass) == (b.chord, b.members_heard, b.bass)
}

fn describe(segment: &KeySegment) -> String {
    format!("{} in {} ({:?})", segment.label().figure(), segment.function.key.name(), segment.heard.chord)
}

fn describe_stated(stated: &StatedRecord) -> String {
    let how = if stated.opens { "opening" } else { "extending" };
    format!("a hypothesis {how} after {} ({})", stated.parent.0, describe_state(&stated.state))
}

/// Describes a state by its chord, members heard, bass, key and keys in play.
pub fn describe_state(state: &ListenerState) -> String {
    format!(
        "{} heard {:#b}, in {}{}, keys {}",
        describe_chord(state),
        state.members_heard,
        state.function.key.name(),
        state.function.tonicized.map_or(String::new(), |k| format!(" tonicizing {}", k.name())),
        describe_play(state),
    )
}

fn describe_chord(state: &ListenerState) -> String {
    let (chord, name) = (state.chord, crate::pitch::tpc_name);
    format!("{} {:?} over {}", name(chord.root), chord.quality, name(state.bass))
}

fn describe_play(state: &ListenerState) -> String {
    let play = state.play;
    format!(
        "{}{}{}",
        if play.opening { "opening " } else { "" },
        play.established.name(),
        play.in_play.map_or(String::new(), |k| format!("/{}", k.name())),
    )
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
