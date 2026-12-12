//! Scratch census: at each slice, for each new reading, how many held hypotheses may open it and how many
//! distinct onward states they leave. Switched on by the environment variable HARMO_STATE_CENSUS.

use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::exits::Exits;
use crate::engine::search::proposals::Proposals;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

pub const PARTS: &[&str] = &[
    "all parents (no state)",
    "key held (key only)",
    "area start",
    "key memory, all (held, open items, cadence)",
    "  of which: held without start",
    "  of which: open items",
    "  of which: last cadence",
    "last segment (chord, bass, start, function)",
    "last 2 segments",
    "last 3 segments",
    "last 4 segments",
    "segments in 8 quarter notes",
    "chord past (chord hypothesis)",
    "memory + last segment",
    "memory + last 2 segments",
    "memory + segments in 8 qn",
    "memory + segments in 8 qn + chord past",
    "memory + whole key past (hypothesis)",
    "EXACT: projected 1-back (what rules read of it)",
    "EXACT: projected memory (fields rules read)",
    "EXACT: projected 1-back + projected memory",
    "  exact without area heard (16 qn)",
    "  exact without key before / own chord / borne out",
    "  exact without tonic heard",
    "  exact without confirmation (cadence, six-four, phrase of start)",
    "  exact without open items",
    "  exact without tonic arrival",
    "  exact without projected 1-back",
    "  exact without dominant waiting (open item)",
    "  exact without six-four waiting (open item)",
    "  exact without goal awaited (open item)",
    "  exact without open items and key before",
    "  exact, 1-back read in full (chord, function) instead of projected",
];

#[derive(Default, Clone)]
pub struct Tally {
    pub slices: u64,
    pub held: u64,
    pub openings: u64,
    pub parents: u64,
    pub distinct: Vec<u64>,
}

pub static TALLY: Mutex<Option<Tally>> = Mutex::new(None);

pub fn is_on() -> bool {
    std::env::var_os("HARMO_STATE_CENSUS").is_some()
}

fn hash_of(value: impl std::fmt::Debug) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{value:?}").hash(&mut hasher);
    hasher.finish()
}

fn segments_back(moment: &Moment, hypothesis: KeyHypothesisId, count: usize, window: Option<f64>) -> u64 {
    let mut parts = Vec::new();
    let mut last = hypothesis;
    let since = window.map(|w| moment.slice().start - w);
    let mut n = 0;
    while last != KeyHypothesisId::NONE {
        let segment = moment.layers.segment(last);
        parts.push(format!(
            "{:?}",
            (
                segment.heard.chord,
                segment.heard.start,
                segment.heard.bass_tpc(),
                segment.function,
                segment.heard.held_bass
            )
        ));
        n += 1;
        let start = moment.slices[segment.heard.start as usize].start;
        match since {
            Some(since) if start <= since => break,
            None if n >= count => break,
            _ => {}
        }
        last = moment.layers.key.get(last).previous;
    }
    hash_of(parts)
}

#[derive(Default, Clone)]
pub struct HeldTally {
    pub slices: u64,
    pub held: u64,
    pub readings: u64,
    pub segments: u64,
    pub states: u64,
}

pub static HELD: Mutex<Option<HeldTally>> = Mutex::new(None);

/// Counts the held hypotheses against their distinct current readings and distinct onward states.
pub fn take_held(moment: &Moment, held: &[KeyHypothesisId], rules: &RuleSet) {
    let readers = crate::engine::search::onward::Readers::of(rules);
    if held.is_empty() {
        return;
    }
    let layers = moment.layers;
    let mut readings = HashSet::new();
    let mut segments = HashSet::new();
    let mut states = HashSet::new();
    for &h in held {
        let segment = layers.segment(h);
        let unit = segment.heard;
        let cur = hash_of((
            unit.chord,
            unit.start,
            unit.members_heard,
            unit.bass,
            unit.held_bass,
            segment.function,
        ));
        readings.insert(hash_of((segment.function, unit.chord, unit.bass_tpc())));
        segments.insert(cur);
        let memory = *layers.key_memory.get(h);
        let previous = layers.key.get(h).previous;
        let back = (previous != KeyHypothesisId::NONE).then(|| {
            projected_back(moment, &layers.segment(previous), &segment.reading(), unit.start as usize)
        });
        states.insert(hash_of((
            cur,
            back,
            projected_memory(moment, &memory, ((unit.start, unit.chord), &readers)),
        )));
    }
    let mut tally = HELD.lock().unwrap();
    let tally = tally.get_or_insert_with(HeldTally::default);
    tally.slices += 1;
    tally.held += held.len() as u64;
    tally.readings += readings.len() as u64;
    tally.segments += segments.len() as u64;
    tally.states += states.len() as u64;
}

pub fn take(moment: &Moment, exits: &Exits, proposals: &Proposals, rules: &RuleSet) {
    let n = exits.keys.len();
    if exits.keys[0].hypothesis == KeyHypothesisId::NONE {
        return;
    }
    // Per exit, per part, a fingerprint (opening-independent); the memory part depends on the opening's key.
    let per_exit: Vec<Vec<u64>> = exits
        .keys
        .iter()
        .map(|exit| {
            let h = exit.hypothesis;
            let chord: ChordHypothesisId = moment.layers.key.get(h).reads;
            let s1 = segments_back(moment, h, 1, None);
            let s2 = segments_back(moment, h, 2, None);
            let s3 = segments_back(moment, h, 3, None);
            let s4 = segments_back(moment, h, 4, None);
            let s8 = segments_back(moment, h, 0, Some(8.0));
            vec![s1, s2, s3, s4, s8, chord.0 as u64, h.0 as u64]
        })
        .collect();
    let mut tally = TALLY.lock().unwrap();
    let tally = tally.get_or_insert_with(Tally::default);
    if tally.distinct.is_empty() {
        tally.distinct = vec![0; PARTS.len()];
    }
    tally.slices += 1;
    tally.held += n as u64;
    let detail_start = exits.detail_start;
    let readers = crate::engine::search::onward::Readers::of(rules);
    for opening in &proposals.openings {
        for level in [0..detail_start, detail_start..n] {
            let admitted: Vec<usize> =
                level.filter(|&i| rules.key.admits(exits.keys[i].held, &opening.reading)).collect();
            if admitted.is_empty() {
                continue;
            }
            tally.openings += 1;
            tally.parents += admitted.len() as u64;
            let key = opening.reading.function.key;
            let start = moment.index as u32;
            let mut sets: Vec<HashSet<u64>> = vec![HashSet::new(); PARTS.len()];
            for &i in &admitted {
                let memory = exits.keys[i].memory.unwrap().entering(key, start);
                let mut held = memory.held;
                let area = held.start;
                held.start = 0;
                let e = &per_exit[i];
                let m = hash_of(memory);
                let values = [
                    0,
                    hash_of(memory.held.key),
                    area as u64,
                    m,
                    hash_of(held),
                    hash_of(memory.open),
                    hash_of(memory.cadence),
                    e[0],
                    e[1],
                    e[2],
                    e[3],
                    e[4],
                    e[5],
                    hash_of((m, e[0])),
                    hash_of((m, e[1])),
                    hash_of((m, e[4])),
                    hash_of((m, e[4], e[5])),
                    hash_of((m, e[6])),
                ];
                let parent_segment = exits.keys[i].segment.unwrap();
                let back = projected_back(moment, &parent_segment, &opening.reading, moment.index);
                let fields = projected_memory(moment, &memory, ((start, opening.reading.chord), &readers));
                let without = |skip: usize| {
                    let mut f = fields.clone();
                    f[skip] = String::new();
                    hash_of((back, f))
                };
                let exact = [
                    hash_of(back),
                    hash_of(&fields),
                    hash_of((back, &fields)),
                    without(0),
                    without(1),
                    without(2),
                    without(3),
                    without(4),
                    without(5),
                    hash_of(&fields),
                    {
                        let goal = memory.open.goal.map(|g| (g.root, g.key, g.heard_in, g.applied));
                        let (_d, x) = (memory.open.dominant.is_some(), memory.open.six_four.is_some());
                        let with_open = |open: String| {
                            let mut f = fields.clone();
                            f[4] = open;
                            hash_of((back, f))
                        };
                        with_open(format!("{:?}", (x, goal)))
                    },
                    {
                        let goal = memory.open.goal.map(|g| (g.root, g.key, g.heard_in, g.applied));
                        let d = memory.open.dominant.is_some();
                        let mut f = fields.clone();
                        f[4] = format!("{:?}", (d, goal));
                        hash_of((back, f))
                    },
                    {
                        let (d, x) = (memory.open.dominant.is_some(), memory.open.six_four.is_some());
                        let mut f = fields.clone();
                        f[4] = format!("{:?}", (d, x));
                        hash_of((back, f))
                    },
                    {
                        let mut f = fields.clone();
                        f[1] = String::new();
                        f[4] = String::new();
                        hash_of((back, f))
                    },
                    hash_of((parent_segment.heard.chord, parent_segment.function, &fields)),
                ];
                let values: Vec<u64> = values.into_iter().chain(exact).collect();
                for (set, value) in sets.iter_mut().zip(values) {
                    set.insert(value);
                }
            }
            for (sum, set) in tally.distinct.iter_mut().zip(&sets) {
                *sum += set.len() as u64;
            }
        }
    }
}

pub fn print() {
    if let Some(t) = HELD.lock().unwrap().as_ref() {
        let per = |x: u64| x as f64 / t.slices.max(1) as f64;
        eprintln!(
            "held census: {:.1} held per slice; {:.1} distinct readings of the current slice (chord, bass, key, function); {:.1} distinct current segments; {:.1} distinct onward states",
            per(t.held),
            per(t.readings),
            per(t.segments),
            per(t.states)
        );
    }
    let tally = TALLY.lock().unwrap();
    let Some(tally) = tally.as_ref() else { return };
    let per = |x: u64| x as f64 / tally.openings.max(1) as f64;
    eprintln!(
        "state census: {} slices, {:.1} held per slice, {:.1} openings per slice, {:.1} admitted parents per opening",
        tally.slices,
        tally.held as f64 / tally.slices.max(1) as f64,
        tally.openings as f64 / tally.slices.max(1) as f64,
        per(tally.parents)
    );
    for (name, sum) in PARTS.iter().zip(&tally.distinct) {
        eprintln!("  distinct by {name}: {:.2} per opening", per(*sum));
    }
}

/// What onward rules read of the segment before the new one, given the new reading.
fn projected_back(
    moment: &Moment,
    previous: &crate::engine::model::KeySegment,
    next: &crate::engine::model::Reading,
    at: usize,
) -> (Option<crate::theory::chord::Chord>, bool, Option<crate::theory::key::Key>) {
    let implied = moment.slices[at].is_single_line().then_some(previous.heard.chord);
    let charged =
        crate::rules::key::raised_fourth::is_charged(&previous.reading(), next, &moment.slices[..at]);
    let tonicized = (next.function.tonicized.is_none()
        && previous.function.key == next.function.key
        && previous.function.tonicized.is_some_and(|t| t.tonic == next.chord.root))
    .then(|| previous.function.tonicized.unwrap());
    (implied, charged, tonicized)
}

/// The fields of the memory as the new segment opens that onward rules read, in groups.
fn projected_memory(
    moment: &Moment,
    memory: &crate::memory::key::KeyMemory,
    (opening, readers): ((u32, crate::theory::chord::Chord), &crate::engine::search::onward::Readers),
) -> Vec<String> {
    let held = &memory.held;
    let phrase = moment.slices[held.start as usize].phrase == moment.slice().phrase;
    // The goal awaited as the segment opens is not read: the goal scored at the next transition is the one
    // that the segment itself leaves.
    let goal: Option<u8> = None;
    let (borne_out, before) =
        crate::rules::key::held::departure::key_before_read(memory, opening, &readers.departure);
    vec![
        format!("{:?}", readers.area_length.then(|| crate::engine::search::onward::area_length(memory))),
        format!("{:?}", (before, borne_out, held.opens_piece)),
        format!("{:?}", held.tonic_heard),
        format!("{:?}", (held.cadence.map(|c| c.level), held.six_four.is_some(), phrase)),
        format!("{:?}", (memory.open.dominant.is_some(), memory.open.six_four.is_some(), goal)),
        format!("{:?}", held.key),
    ]
}
