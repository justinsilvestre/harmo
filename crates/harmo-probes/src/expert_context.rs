//! An upper-bound probe, not a rule of the analysis: it gives the conditional forms of three rules
//! what the main expert's analysis says of the music heard before each slice, in place of the
//! listener's own memory, to measure the most each form could gain if the memory were as good as the
//! expert's reading. It reads the ground truth, so it is only switched on by `bench --expert-context`
//! and is never part of the rule catalog.
//!
//! The three forms, from the listener-memory design's examples:
//! - `probe.expert_phrase_tonic`: a tonic at the start of a phrase that follows a cadence on it
//!   is not charged for its notes outside the chord as `chord.ornamental_dissonance` charges them.
//! - `probe.expert_pace`: a chord change is judged by `chord.strong_beat` against the metric level at
//!   which the chords have been changing, not against the downbeat alone.
//! - `probe.expert_explained`: notes heard earlier as chromatic members of a chord in a key do not count
//!   against that key in `key.context_profile`.
//!
//! Each probe scores the difference between the conditional form and the rule it modifies,
//! so that with the probe at the modified rule's weight, the two together score as the conditional form.

pub(crate) mod facts;

use facts::{PieceContext, piece_context};
use harmo::engine::chord::hooks::{ChordCloseContext, ChordHook, ChordSliceContext, ChordTransitionContext};
use harmo::engine::key::contexts::KeySliceContext;
use harmo::engine::key::hooks::KeyHook;
use harmo::engine::rule::{Hook, Param, Rule, Topic};
use harmo::memory::pitch::PitchMemory;
use harmo::rules::chord::fit::assess_dissonance;
use harmo::rules::key::context::assess_context_fit;
use harmo::score::slicing::Slice;
use harmo_bench::runner::BenchPiece;
use std::cell::RefCell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

pub const RULES: &[Rule] = &[
    Rule {
        id: "probe.expert_phrase_tonic",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Probe only: takes back chord.ornamental_dissonance's charge for a tonic at the start of a \
                  phrase that follows the expert's cadence on that tonic.",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 2.625,
        params: &[],
        hooks: &[Hook::Key(KeyHook::Slice(phrase_tonic))],
    },
    Rule {
        id: "probe.expert_pace",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Probe only: rescores chord.strong_beat against the metric level at which the expert's \
                  chords have changed so far.",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 0.5,
        params: &[PACE_SHIFT, PACE_FLOOR, PACE_SOURCE],
        hooks: &[Hook::Chord(ChordHook::Transition(pace))],
    },
    Rule {
        id: "probe.expert_pace_bass",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Probe only: rescores chord.bass_change, counting bass changes at the metric level of the \
                  pace heard before the segment rather than on every beat.",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 0.5,
        params: &[PACE_SOURCE_FIRST, BASS_FLOOR],
        hooks: &[Hook::Chord(ChordHook::Close(pace_bass))],
    },
    Rule {
        id: "probe.expert_pace_hold",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Chord,
        summary: "Probe only: charges a chord that goes on through a slice where the notes sound a new \
                  harmony at a metric level as strong as the pace heard before it.",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 0.5,
        params: &[PACE_SOURCE_FIRST, HOLD_FLOOR, HOLD_FOREIGN],
        hooks: &[Hook::Chord(ChordHook::Slice(pace_hold))],
    },
    Rule {
        id: "probe.expert_explained",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Probe only: rescores key.context_profile without the notes that the expert heard earlier \
                  as chromatic members of a chord in the reading's key.",
        citations: &[],
        principles: &[],
        explainers: &[],
        default_weight: 0.5,
        params: &[EXPLAINED_SHARE, EXPLAINED_AT_CLOSE, EXPLAINED_FOR_OTHER],
        hooks: &[Hook::Key(KeyHook::Slice(explained)), Hook::Key(KeyHook::Close(explained_at_close))],
    },
];

/// How far the reference level moves from the downbeat toward the pace's level: 1 moves it all the way.
const PACE_SHIFT: Param =
    Param { index: 0, name: "shift", default: 1.0, unit: "ratio", provenance: "probe setting" };

/// The weakest metric level the pace may set as the reference.
const PACE_FLOOR: Param =
    Param { index: 1, name: "floor", default: 0.0, unit: "metric level", provenance: "probe setting" };

/// Where the pace comes from: 0, the expert's chord changes; 1, the new harmonies the notes sound.
const PACE_SOURCE: Param =
    Param { index: 2, name: "source", default: 0.0, unit: "switch", provenance: "probe setting" };
const PACE_SOURCE_FIRST: Param = Param { index: 0, ..PACE_SOURCE };

/// The weakest metric level at which `probe.expert_pace_bass` counts a bass change.
const BASS_FLOOR: Param =
    Param { index: 1, name: "floor", default: 1.0, unit: "metric level", provenance: "probe setting" };

/// The weakest metric level at which `probe.expert_pace_hold` charges a chord for going on.
const HOLD_FLOOR: Param =
    Param { index: 1, name: "floor", default: 1.0, unit: "metric level", provenance: "probe setting" };

/// How many of the new pitch classes must lie outside the chord for `probe.expert_pace_hold` to charge it.
const HOLD_FOREIGN: Param =
    Param { index: 2, name: "foreign", default: 0.0, unit: "pitch classes", provenance: "probe setting" };

/// The share of an explained note's weight taken out of the pitch memory for the key it was explained in.
const EXPLAINED_SHARE: Param =
    Param { index: 0, name: "share", default: 1.0, unit: "ratio", provenance: "probe setting" };

/// Whether the probe scores each segment's slices once the segment closes (1), as a close hook
/// reading the listener's memory must, rather than at each slice (0).
const EXPLAINED_AT_CLOSE: Param =
    Param { index: 1, name: "at_close", default: 0.0, unit: "switch", provenance: "probe setting" };

/// Whether the notes count less for the keys other than the one the expert explained them in (1),
/// rather than against that key (0).
const EXPLAINED_FOR_OTHER: Param =
    Param { index: 2, name: "for_other", default: 0.0, unit: "switch", provenance: "probe setting" };

/// Which uses are on, as a comma-separated list of `phrase_tonic`, `pace` and `explained`.
pub static USES: OnceLock<String> = OnceLock::new();

/// Sets the uses that are on and returns their probe rules.
pub fn rules_for(uses: &str) -> Vec<Rule> {
    let _ = USES.set(uses.to_string());
    let is_on = |rule: &&Rule| uses.split(',').any(|u| rule.id == format!("probe.expert_{u}"));
    RULES.iter().filter(is_on).copied().collect()
}

thread_local! {
    /// The address of the slices of the piece being analyzed on this thread, and its context.
    static CONTEXT: RefCell<(usize, PieceContext)> = RefCell::new((0, PieceContext::default()));
}

/// Prepares the probe for a piece about to be analyzed on this thread, if it is on.
pub fn install(piece: &BenchPiece) {
    if USES.get().is_none() {
        return;
    }
    let context = piece_context(piece);
    let quarters = |at: &dyn Fn(usize) -> bool| -> u64 {
        let duration: f64 =
            (0..piece.slices.len()).filter(|&i| at(i)).map(|i| piece.slices[i].duration).sum();
        (duration * 1000.0) as u64
    };
    let label = |i: usize| facts::label_at(piece, piece.slices[i].start);
    let is_tonic_there = |i: usize| {
        context.phrase_tonic[i].is_some_and(|key| {
            label(i).is_some_and(|l| l.key == key && l.tonicized.is_none() && l.root == key.tonic)
        })
    };
    let has_explained =
        |i: usize| label(i).is_some_and(|l| context.explained[i].iter().any(|(k, _)| *k == l.key));
    let total = quarters(&|_| true);
    for (probe, at) in [(0, quarters(&is_tonic_there)), (2, quarters(&has_explained))] {
        MUSIC[probe][0].fetch_add(at, Ordering::Relaxed);
        MUSIC[probe][1].fetch_add(total, Ordering::Relaxed);
    }
    for (i, slice) in piece.slices.iter().enumerate() {
        let weight = (slice.duration * 1000.0) as u64;
        let both = context.pace_level[i].zip(context.notes_pace[i]);
        PACE_AGREEMENT[0].fetch_add(weight, Ordering::Relaxed);
        if let Some((expert, notes)) = both {
            PACE_AGREEMENT[1].fetch_add(weight, Ordering::Relaxed);
            let index = 2 + usize::from(notes > expert) + 2 * usize::from(notes < expert);
            PACE_AGREEMENT[index].fetch_add(weight, Ordering::Relaxed);
        }
    }
    CONTEXT.with(|c| *c.borrow_mut() = (piece.slices.as_ptr() as usize, context));
}

/// Calls `read` with the context and the index of `slice` in the piece installed on this thread.
fn with_context<T>(slice: &Slice, read: impl FnOnce(&PieceContext, usize) -> T) -> Option<T> {
    CONTEXT.with(|c| {
        let (base, context) = &*c.borrow();
        let index = (slice as *const Slice as usize).checked_sub(*base)? / size_of::<Slice>();
        (index < context.len()).then(|| read(context, index))
    })
}

/// Counts, for each probe, the scorings at the places it targets, those it changed, and the total change.
pub static TALLIES: [[AtomicU64; 3]; 5] = [const { [const { AtomicU64::new(0) }; 3] }; 5];

/// For each probe, the quarter notes where the expert's own label is in the place the probe targets,
/// and the quarter notes of all the pieces, in thousandths.
static MUSIC: [[AtomicU64; 2]; 3] = [const { [const { AtomicU64::new(0) }; 2] }; 3];

/// The quarter notes, in thousandths, of all slices, of those where both paces are known, and of those
/// where the notes' pace equals the expert's, is stronger, and is weaker.
static PACE_AGREEMENT: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

fn tally(probe: usize, change: f32) {
    let tallies = &TALLIES[probe];
    tallies[0].fetch_add(1, Ordering::Relaxed);
    if change.abs() > 1e-6 {
        tallies[1].fetch_add(1, Ordering::Relaxed);
        tallies[2].fetch_add((change.abs() * 1000.0) as u64, Ordering::Relaxed);
    }
}

/// Prints the tallies: how many scorings each probe met at its places and how much it changed them.
pub fn print_tallies() {
    let names = ["phrase_tonic", "pace", "explained", "pace_bass", "pace_hold"];
    for (name, music) in names.iter().zip(&MUSIC) {
        let [at, total] = music.each_ref().map(|t| t.load(Ordering::Relaxed));
        if at > 0 {
            println!(
                "expert context {name}: the expert's label is at its places in {:.2}% of the music",
                100.0 * at as f64 / total as f64
            );
        }
    }
    let [all, both, same, stronger, weaker] =
        PACE_AGREEMENT.each_ref().map(|t| t.load(Ordering::Relaxed) as f64);
    if both > 0.0 {
        println!(
            "pace: both known in {:.1}% of the music; there the notes' pace equals the expert's in {:.1}%, is stronger in {:.1}%, weaker in {:.1}%",
            100.0 * both / all,
            100.0 * same / both,
            100.0 * stronger / both,
            100.0 * weaker / both
        );
    }
    for (name, tallies) in names.iter().zip(&TALLIES) {
        let [targeted, changed, total] = tallies.each_ref().map(|t| t.load(Ordering::Relaxed));
        if targeted == 0 {
            continue;
        }
        let mean = total as f64 / 1000.0 / changed.max(1) as f64;
        println!(
            "expert context {name}: {targeted} scorings at its places, {changed} changed ({:.1}%), mean change {mean:.3} (unweighted)",
            100.0 * changed as f64 / targeted as f64
        );
    }
}

fn phrase_tonic(context: &KeySliceContext, _: &[f64]) -> f32 {
    let Some(Some(key)) = with_context(context.slice, |c, i| c.phrase_tonic[i]) else { return 0.0 };
    let (chord, function) = (context.reading.chord, context.reading.function);
    if function.key != key || function.tonicized.is_some() || chord.root != key.tonic {
        return 0.0;
    }
    let params = harmo::rules::chord::fit::RULES[1].default_params();
    let chord_context = ChordSliceContext::at(context.slices, context.index, chord, context.is_opening);
    let refund = -assess_dissonance(&chord_context, &params, &mut harmo::engine::finding::Silent);
    tally(0, refund);
    refund
}

fn pace(context: &ChordTransitionContext, params: &[f64]) -> f32 {
    if context.previous.is_none() {
        return 0.0;
    }
    let source = PACE_SOURCE.read(params);
    let Some(Some(pace_level)) = with_context(context.slice, |c, i| c.pace(source, i)) else { return 0.0 };
    let shift = PACE_SHIFT.read(params) as f32;
    let pace_level = pace_level.max(PACE_FLOOR.read(params) as u8).min(4);
    let reference = 4.0 - shift * (4.0 - f32::from(pace_level));
    let level = f32::from(context.slice.metric_level);
    let change = ((level - reference).min(0.0) - (level - 4.0)) / 4.0;
    tally(1, change);
    change
}

fn pace_bass(context: &ChordCloseContext, params: &[f64]) -> f32 {
    let Some(first) = context.slices.first() else { return 0.0 };
    let source = PACE_SOURCE_FIRST.read(params);
    let Some(Some(level)) = with_context(first, |c, i| c.pace(source, i)) else { return 0.0 };
    let bass_params = harmo::rules::chord::bass::RULES[0].default_params();
    let level = level.max(BASS_FLOOR.read(params) as u8).min(4);
    let paced = [f64::from(level), bass_params[1]];
    let change = harmo::rules::chord::bass::bass_change(context, &paced)
        - harmo::rules::chord::bass::bass_change(context, &bass_params);
    tally(3, change);
    change
}

fn pace_hold(context: &ChordSliceContext, params: &[f64]) -> f32 {
    if context.is_opening {
        return 0.0;
    }
    let source = PACE_SOURCE_FIRST.read(params);
    let floor = HOLD_FLOOR.read(params) as u8;
    let Some(Some(level)) =
        with_context(context.slice, |c, i| c.new_harmony[i].then(|| c.pace(source, i)).flatten())
    else {
        return 0.0;
    };
    let foreign = HOLD_FOREIGN.read(params) as usize;
    let is_foreign = foreign == 0 || new_outside(context) >= foreign;
    let change = if is_foreign && context.slice.metric_level >= level.max(floor) { -1.0 } else { 0.0 };
    tally(4, change);
    change
}

/// Counts the pitch classes struck in the slice, absent from the slice before, that the chord leaves out.
fn new_outside(context: &ChordSliceContext) -> usize {
    let class = |tpc| harmo::pitch::pitch_class(tpc);
    let before: u16 = context.index.checked_sub(1).map_or(0, |previous| {
        context.slices[previous].notes.iter().fold(0, |set, n| set | (1 << class(n.tpc)))
    });
    let struck = context.slice.notes.iter().filter(|n| n.attacked && before & (1 << class(n.tpc)) == 0);
    let outside = struck.filter(|n| context.chord.member_index_enharmonic(n.tpc).is_none());
    let set: u16 = outside.fold(0, |set, n| set | (1 << class(n.tpc)));
    set.count_ones() as usize
}

fn explained(context: &KeySliceContext, params: &[f64]) -> f32 {
    if EXPLAINED_AT_CLOSE.read(params) != 0.0 {
        return 0.0;
    }
    explained_change(context, params)
}

fn explained_at_close(context: &harmo::engine::key::contexts::KeyCloseContext, params: &[f64]) -> f32 {
    if EXPLAINED_AT_CLOSE.read(params) == 0.0 {
        return 0.0;
    }
    let reading = context.segment.reading();
    let (slices, first) = (context.history.slices, context.segment.heard.start as usize);
    let change_at = |index: usize| {
        let pitch = context.history.pitch_at(index);
        let (slice, next_slice) = (&slices[index], slices.get(index + 1));
        let is_opening = index == first;
        let at = KeySliceContext { slice, next_slice, slices, index, reading: &reading, is_opening, pitch };
        explained_change(&at, params)
    };
    (first..first + context.slices.len()).map(change_at).sum()
}

fn explained_change(context: &KeySliceContext, params: &[f64]) -> f32 {
    let key = context.reading.function.key;
    let for_other = EXPLAINED_FOR_OTHER.read(params) != 0.0;
    let weights = with_context(context.slice, |c, i| {
        let others = c.explained[i].iter().filter(|(k, _)| *k != key);
        let summed = others.fold([0.0f32; 12], |sum, (_, w)| std::array::from_fn(|pc| sum[pc] + w[pc]));
        match for_other {
            true => summed.iter().any(|w| *w > 0.0).then_some(summed),
            false => c.explained[i].iter().find(|(k, _)| *k == key).map(|(_, weights)| *weights),
        }
    });
    let Some(Some(explained)) = weights else { return 0.0 };
    let share = EXPLAINED_SHARE.read(params) as f32;
    let mut pitch: PitchMemory = *context.pitch;
    for (weight, taken) in pitch.weights.iter_mut().zip(explained) {
        *weight = (*weight - share * taken).max(0.0);
    }
    let fit_params = harmo::rules::key::context::RULES[0].default_params();
    let silent = &mut harmo::engine::finding::Silent;
    let without = KeySliceContext { pitch: &pitch, ..*context };
    let change =
        assess_context_fit(&without, &fit_params, silent) - assess_context_fit(context, &fit_params, silent);
    tally(2, change);
    change
}
