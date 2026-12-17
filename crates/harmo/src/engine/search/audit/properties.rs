//! Checks of the listener-state search's design (docs/design/listener-state.md) on the record of what it held
//! (`Config::record_holding`) and the layers it stored. Each returns the cases that break its property, each
//! naming the slice and what broke it; none means the property holds. The tests of the harmo crate run them on
//! constructed progressions and those of harmo-bench on real pieces.

use super::listener::{ListenerRecord, StatedRecord};
use super::{Outcome, SliceAudit};
use crate::engine::layers::Layers;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::engine::search::Analysis;
use crate::engine::search::listener::merge::identity;
use crate::engine::search::listener::state::ListenerState;
use crate::memory::key::play::{KeyPlay, Locals};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::rules::chord::in_texture::{PointsAway, points_away_in_texture, states_no_chord_in_texture};
use crate::rules::function::vocabulary::interpret;
use crate::rules::key::in_play::raised_sixth_rises;
use crate::rules::key::opening::holds_notes;
use crate::rules::key::sign::sign_of;
use crate::score::slicing::Slice;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, all_keys};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Property 1, readings enter only by events: every segment stored that opens a new chord does so where the
/// notes point away from the chord before it, and every segment in a key other than the one its history held
/// opens at a sign of that key, at the music going on in the key before a key in play, where the chord brings
/// that key into play, or, at the first slice, in a key whose scale holds the notes (unless the scale test was set
/// aside there). A segment named anew in another key as it goes on is named so only where that key comes into
/// play at the slice (`listener::answers::name_in_keys_brought_in`).
pub fn readings_without_event(analysis: &Analysis, slices: &[Slice]) -> Vec<String> {
    let layers = &analysis.layers;
    let mut found = Vec::new();
    for (slice, ranking) in layers.key.rankings().enumerate() {
        let undone =
            analysis.holding.get(slice).and_then(|a| a.listener.as_ref()).is_some_and(|r| r.ruled.undone);
        for id in (0..ranking.len()).map(|position| ranking.get(position)) {
            let hypothesis = layers.key.get(id);
            if hypothesis.parent != hypothesis.previous {
                found.extend(named_anew_without_event(layers, (slice, id)));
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
    let points_away = match layers.texture.as_deref() {
        Some(analysis) => {
            states_no_chord_in_texture(slices, slice, analysis)
                || !matches!(
                    points_away_in_texture(slices, slice, before.heard.chord, analysis),
                    PointsAway::No
                )
        }
        None => points_to_new_chord(slices, slice, before.heard.chord),
    };
    if is_new && !points_away {
        return Some(format!(
            "slice {slice}: {name} enters after {} with nothing pointing away",
            describe(&before)
        ));
    }
    if let Some(note) = altered_member(segment.heard.chord, slices, slice).filter(|_| is_new) {
        return Some(format!("slice {slice}: {name} enters where its member sounds altered, as {note}"));
    }
    let memory = layers.closed_memory(parent, slices);
    let held = memory.held.key;
    let bass = segment.heard.bass_tpc();
    let signed_from =
        |held: Key| sign_of(Some(held), Some(before.reading()), (&reading, bass), (slices, slice)).is_some();
    let play = memory.play;
    let signed = signed_from(held) || signed_from(play.established) || play.locals.keys().any(signed_from);
    let entered = key == held || signed || memory.play.holds(key) || brought_in(layers, id, play, key);
    (!entered)
        .then(|| format!("slice {slice}: {name} enters from {} with no sign of {}", held.name(), key.name()))
}

/// Reports whether a key out of play before a hypothesis's slice, `before`, is in play at it: the chord brings it in.
fn brought_in(layers: &Layers, id: KeyHypothesisId, before: KeyPlay, key: Key) -> bool {
    !before.holds(key) && layers.key_memory.keys_now(id).is_some_and(|now| now.play.holds(key))
}

/// Describes a hypothesis that goes on with its segment but names it in another key than the hypothesis it
/// extends, where that key is not in play at its slice.
fn named_anew_without_event(layers: &Layers, (slice, id): (usize, KeyHypothesisId)) -> Option<String> {
    let hypothesis = layers.key.get(id);
    let extended = layers.key.get(hypothesis.parent);
    if extended.unit == hypothesis.unit {
        return None;
    }
    let key = hypothesis.unit.key;
    let named = layers.key_memory.keys_now(id).is_some_and(|now| now.play.holds(key));
    (!named).then(|| {
        let name = describe(&layers.segment(id));
        format!("slice {slice}: {name} is named anew in {} where it is not in play", key.name())
    })
}

/// Returns a note of slice `index` that sounds a member of the chord altered: the same letter with another
/// accidental, as F sharp against a D minor chord (docs/design/listener-state.md, "Four states of a reading"),
/// unless the member sounds with it and the note's line passes through it or turns on it by step, as a
/// chromatic passing or neighbor tone (Kostka, Payne and Almén 2023, p. 187).
fn altered_member(chord: crate::theory::chord::Chord, slices: &[Slice], index: usize) -> Option<String> {
    use crate::rules::chord::nonchord_tone::{NonchordKind, NoteLine};
    let slice = &slices[index];
    let sounds = |tpc: crate::pitch::Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let against =
        |tpc: crate::pitch::Tpc| move |m: &crate::pitch::Tpc| *m != tpc && (m - tpc).rem_euclid(7) == 0;
    let is_chromatic_tone = |note: &crate::score::slicing::SliceNote| {
        let kind = NoteLine::of(slices, index, note).kind(false, false);
        matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone))
    };
    let altered = |note: &&crate::score::slicing::SliceNote| {
        let beside = chord.members().filter(|&m| sounds(m)).any(|m| against(note.tpc)(&m));
        chord.members().any(|m| against(note.tpc)(&m)) && !(beside && is_chromatic_tone(note))
    };
    slice.notes.iter().find(altered).map(|note| crate::pitch::tpc_name(note.tpc))
}

/// Property 1, a key in play: a local tonic comes into play, in a state held, only by a chord read in it, in either
/// mode, or by its tonic triad, however read (whose signs `memory::key::play` tests), or by a chord with a note
/// outside the key established,
/// the accidental that "create[s] a leading tone to the root of the chord being tonicized" (Kostka, Payne and
/// Almén 2023, p. 256), or, as the key on a minor key's lowered seventh, by that minor key's raised sixth moving up
/// to the lowered seventh (docs/design/listener-state.md, "A minor key's scale, as the signs read it").
pub fn local_tonics_without_event(holding: &[SliceAudit], slices: &[Slice]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        for stated in kept(record).map(|(at, _)| &record.stated[at]) {
            let (state, before) = (&stated.state, stated.play_before);
            let is_new = |local: &Key| !before.locals.has_tonic(local.tonic);
            let Some(local) = state.play.locals.keys().find(is_new) else { continue };
            let established = state.play.established;
            let read_in_it = state.function.key.tonic == local.tonic || is_tonic_triad(state, local);
            let minors = std::iter::once(before.established).chain(before.locals.keys());
            let stepped = minors
                .filter(|minor| minor.tonic - 2 == local.tonic)
                .any(|minor| raised_sixth_rises(minor, slices, slice));
            if !read_in_it && !stepped && is_diatonic(state.chord, established) {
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

/// Property 2, first part: no two hypotheses held after a slice leave the same state, whatever their answers to
/// its open questions, and no two answers carried beside one are the same.
pub fn states_held_twice(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let mut seen: HashMap<ListenerState, usize> = HashMap::new();
        for &at in &record.held {
            let state = record.stated[at].state.without_answers();
            if let Some(first) = seen.insert(state, at) {
                found.push(format!("slice {slice}: hypotheses {first} and {at} held for {state:?}"));
            }
        }
        let mut answers: HashMap<&ListenerState, usize> = HashMap::new();
        for (at, _) in kept(record) {
            let state = &record.stated[at].state;
            if let Some(first) = answers.insert(state, at) {
                found.push(format!(
                    "slice {slice}: hypotheses {first} and {at} carry one answer of {state:?}"
                ));
            }
        }
        for &(at, held) in &record.answers {
            let (answer, own) = (&record.stated[at].state, &record.stated[record.held[held]].state);
            if answer.without_answers() != own.without_answers() {
                found.push(format!("slice {slice}: hypothesis {at} carried beside another state"));
            }
        }
    }
    found
}

/// Property 3, the harmony a line implies: wherever the notes state no chord, every state kept whose chord holds
/// every note sounding, with no change of chord in play, is held as a chord the notes imply, so that the chords
/// holding those notes are answers of one state (decision 13); and no state whose chord lacks a note sounding,
/// or that the notes state, is held so.
pub fn implied_chords_apart(holding: &[SliceAudit], slices: &[Slice]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let Some(notes) = slices.get(slice).map(|s| &s.notes) else { continue };
        let classes = notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
        let no_chord = states_no_chord(slices, slice);
        for (at, _) in kept(record) {
            let state = &record.stated[at].state;
            let holds = notes.iter().all(|note| state.chord.member_index_enharmonic(note.tpc).is_some());
            let implied = no_chord && holds && state.listening.change.is_none();
            if state.implied != implied.then_some(classes) {
                let how = if implied { "not held as implied" } else { "held as implied" };
                found.push(format!("slice {slice}: {} {how}", describe_state(state)));
            }
        }
    }
    found
}

/// Returns each hypothesis kept after a slice, held for its state or carried beside one as an answer, as its index
/// in `stated` with its position among those stored: those held first, then the answers carried.
fn kept(record: &ListenerRecord) -> impl Iterator<Item = (usize, usize)> + '_ {
    record
        .held
        .iter()
        .copied()
        .chain(record.answers.iter().map(|&(at, _)| at))
        .enumerate()
        .map(|(i, at)| (at, i))
}

/// Property 2, second part: the history of every hypothesis merged into one held for its state, on an extension
/// or where a segment opens, is recorded among the pasts of the hypothesis stored for it; so are the histories
/// merged into it where its own segment opened, and those merged where the segment of the one held opened.
pub fn pasts_not_kept(holding: &[SliceAudit], layers: &Layers) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let held: HashMap<ListenerState, usize> =
            kept(record).map(|(at, i)| (identity(&record.stated[at].state), i)).collect();
        for (at, i) in kept(record).filter(|&(_, i)| i < record.stored.len()) {
            let pasts: Vec<_> = layers.merged.pasts_of(record.stored[i]).collect();
            let own = &record.stated[at];
            for merged in &own.opening_merged {
                if !pasts.contains(&merged.hypothesis) {
                    found
                        .push(format!("slice {slice}: {:?} merged where the segment opened is lost", merged));
                }
            }
        }
        let held_at: HashSet<usize> = kept(record).map(|(at, _)| at).collect();
        for (_, stated) in record.stated.iter().enumerate().filter(|(at, _)| !held_at.contains(at)) {
            let Some(&i) = held.get(&identity(&stated.state)) else {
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
        let held: HashMap<ListenerState, usize> =
            kept(record).map(|(at, _)| (identity(&record.stated[at].state), at)).collect();
        let held_at: HashSet<usize> = kept(record).map(|(at, _)| at).collect();
        for (_, stated) in record.stated.iter().enumerate().filter(|(at, _)| !held_at.contains(at)) {
            let Some(&at) = held.get(&identity(&stated.state)) else { continue };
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
    let Some((at, _)) = kept(record).find(|&(_, position)| position == i) else { return Vec::new() };
    let held = &record.stated[at];
    let pasts: Vec<_> = layers.merged.pasts_of(stored).collect();
    let what = describe_stated(stated);
    let mut found = Vec::new();
    if stated.parent != KeyHypothesisId::NONE
        && stated.parent != held.parent
        && !pasts.contains(&stated.parent)
    {
        found.push(format!("slice {slice}: {what} is not among the pasts of hypothesis {}", stored.0));
    }
    for merged in &stated.opening_merged {
        if !pasts.contains(&merged.hypothesis) {
            found.push(format!(
                "slice {slice}: hypothesis {} merged where {what} opened is lost with it",
                merged.hypothesis.0
            ));
        }
    }
    found
}

/// Property 3, a key in play: wherever a state held has a local tonic X in play within the key established K,
/// that one state carries both answers, the chord named in X (modulated to) and in K (tonicized within), wherever
/// the vocabulary names the chord in that key, and both are stored, so that both are offered. Where an answer is
/// missing, says which other states held name the same chord in that key, if any.
pub fn local_tonic_answers_missing(holding: &[SliceAudit]) -> Vec<String> {
    let mut found = Vec::new();
    for (slice, record) in records(holding) {
        let mut answers: HashMap<ListenerState, Vec<Key>> = HashMap::new();
        for (at, _) in kept(record).filter(|&(_, position)| position < record.stored.len()) {
            let state = &record.stated[at].state;
            answers.entry(state.without_answers()).or_default().push(state.function.key);
        }
        for &at in &record.held {
            let state = &record.stated[at].state;
            let Some(local) = state.play.in_play().filter(|_| !state.play.opening) else { continue };
            let keys = answers.get(&state.without_answers()).map_or(&[][..], Vec::as_slice);
            let established = state.play.established;
            for (answer, key) in [("modulated to", local), ("tonicized within", established)] {
                if keys.contains(&key) || interpret(key, state.chord).is_empty() {
                    continue;
                }
                let apart: Vec<String> = kept(record)
                    .map(|(at, _)| &record.stated[at].state)
                    .filter(|s| s.function.key == key && same_chord(s, state))
                    .map(describe_play)
                    .collect();
                found.push(format!(
                    "slice {slice}: {} with {} in play within {}: not carried {answer} {}{}",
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

/// Property 5, no score is computed: every chord and key hypothesis stored scores nothing, described by the slice
/// at which it was stored.
pub fn scores_computed(analysis: &Analysis) -> Vec<String> {
    let layers = &analysis.layers;
    let chords =
        layers.chord.hypotheses.iter().filter(|h| h.score != 0.0).map(|h| (h.reads, "chord", h.score));
    let keys = layers.key.hypotheses.iter().filter(|h| h.score != 0.0);
    let keys = keys.map(|h| (layers.chord.get(h.reads).reads, "key", h.score));
    chords
        .chain(keys)
        .map(|(slice, layer, score)| format!("a {layer} hypothesis at slice {slice} scores {score}"))
        .collect()
}

/// Property 5: the states held after each slice, each with every answer carried for it, as sorted fingerprints,
/// for comparing runs.
pub fn states_held(holding: &[SliceAudit]) -> Vec<Vec<u64>> {
    let of = |record: &ListenerRecord| {
        let held = held_states(record);
        let mut states: Vec<u64> = kept(record).map(|(at, _)| hash(&held[at])).collect();
        states.sort_unstable();
        states
    };
    holding.iter().map(|audit| audit.listener.as_ref().map(of).unwrap_or_default()).collect()
}

/// Returns the state each stated hypothesis leaves as it is held: with the local tonics of every hypothesis stated
/// for the same state, where the key set merges them (`search::listener::merge`).
fn held_states(record: &ListenerRecord) -> Vec<ListenerState> {
    let mut locals: HashMap<ListenerState, Locals> = HashMap::new();
    for stated in &record.stated {
        let entry = locals.entry(identity(&stated.state)).or_insert(stated.state.play.locals);
        *entry = entry.union(stated.state.play.locals);
    }
    let held = |state: &ListenerState| {
        let locals = locals[&identity(state)];
        ListenerState { play: KeyPlay { locals, ..state.play }, ..*state }
    };
    record.stated.iter().map(|stated| held(&stated.state)).collect()
}

/// Describes where two runs first hold different sets of states, and at how many slices they differ, giving a
/// state held in one run and not the other.
pub fn states_differ(base: &[SliceAudit], changed: &[SliceAudit]) -> Option<String> {
    let (a, b) = (states_held(base), states_held(changed));
    let slices: Vec<usize> = (0..a.len().max(b.len())).filter(|&s| a.get(s) != b.get(s)).collect();
    let first = *slices.first()?;
    let state_of = |holding: &[SliceAudit], print: u64| {
        let record = holding.get(first)?.listener.as_ref()?;
        let held = held_states(record);
        kept(record).map(|(at, _)| held[at]).find(|s| hash(s) == print)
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
        play.locals.keys().map(|k| format!("/{}", k.name())).collect::<String>(),
    )
}

fn hash(value: &impl Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}
