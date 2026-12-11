//! Rules about where a change of key is heard to begin: at the pivot chord, before the first chord
//! that belongs only to the new key. Both are round 11 trials, off by default.

use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::theory::diatonic::is_diatonic;

pub const RULES: &[Rule] = &[
    Rule {
        id: "key.late_change",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Prefer to hear a change of key at its pivot. Entering a key costs for each quarter \
                  note of the chords just before, heard in the old key, that belong to the new key \
                  but not the old one: had the music gone on in the old key they would be applied \
                  chords, but since it goes on in the new key they were already in it. The chords \
                  counted run back from the change until a chord of the old key alone, another key, \
                  or the horizon; the `applied_only` switch counts only chords heard as applied \
                  to the new key's tonic. Off by default (round 11 trial).",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 256 (a chord heard as V/vi because the passage goes on in the main key; had it gone on in the new key, a modulation)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "pp. 304, 312 (the point of modulation is the first chord that functions more convincingly in the second key; the common chord is the one before it)",
            },
        ],
        principles: &[],
        explainers: &[],
        default_weight: 0.0,
        params: &[HORIZON, APPLIED_ONLY],
        hooks: &[Hook::Key(KeyHook::Transition(late_change))],
    },
    Rule {
        id: "key.late_tone",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Prefer to change key soon after a tone of the new key that the old key lacks. \
                  Entering a key costs by how long before the change, while the hypothesis stayed \
                  in the old key, the first such tone sounded, up to the horizon. Off by default \
                  (round 11 trial).",
        citations: &[Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (the consistent use of accidentals that distinguish the second key from the first as evidence of a modulation)",
        }],
        principles: &[],
        explainers: &[],
        default_weight: 0.0,
        params: &[HORIZON],
        hooks: &[Hook::Key(KeyHook::Transition(late_tone))],
    },
];

/// How far back before a change of key the chords or tones are looked for.
const HORIZON: Param = Param {
    index: 0,
    name: "horizon",
    default: 8.0,
    unit: "quarter notes",
    provenance: "chosen: round 11 trial, about two bars; measured: round 11 (key.late_change at weight 0.25, horizon 4 / 8: tune full -0.11 / -0.13; at weight 0.125 with a second parent in another key, horizon 8 / 32: -0.02 / -0.03 against that search; not adopted)",
};

/// When above 0, counts only chords heard as applied to the new key's tonic.
const APPLIED_ONLY: Param = Param {
    index: 1,
    name: "applied_only",
    default: 0.0,
    unit: "switch",
    provenance: "measured: round 11 (weight 0.25 / 0.5: tune full +0.00 / +0.00, key now -0.08 / -0.09; not adopted)",
};

/// Charges, in quarter notes, the chords heard in the old key just before the change that
/// belong to the new key alone.
fn late_change(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    let (old, new) = (previous.function.key, context.next.function.key);
    if old == new {
        return 0.0;
    }
    let horizon = HORIZON.read(params);
    let (mut heard, mut charged) = (0.0, 0.0);
    for segment in context.history.segments() {
        if segment.function.key != old || heard >= horizon {
            break;
        }
        let (in_old, in_new) = (is_diatonic(segment.heard.chord, old), is_diatonic(segment.heard.chord, new));
        if in_old && !in_new {
            break;
        }
        let is_counted = if APPLIED_ONLY.read(params) > 0.0 {
            segment.function.tonicized.is_some_and(|t| t.tonic == new.tonic)
        } else {
            in_new && !in_old
        };
        if is_counted {
            charged += segment.heard.duration.min(horizon - heard);
        }
        heard += segment.heard.duration;
    }
    -(charged as f32)
}

/// Charges, in quarter notes, how long before the change a tone of the new key outside the old
/// key first sounded, within the hypothesis's stretch in the old key.
fn late_tone(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    let (old, new) = (previous.function.key, context.next.function.key);
    if old == new {
        return 0.0;
    }
    let now = context.slice.start;
    let mut stretch_start = now;
    for segment in context.history.segments().take_while(|s| s.function.key == old) {
        stretch_start = context.history.slices[segment.heard.start as usize].start;
    }
    let from = stretch_start.max(now - HORIZON.read(params));
    let slices = context.history.slices;
    let first = slices
        .iter()
        .skip_while(|s| s.start + s.duration <= from)
        .take_while(|s| s.start < now)
        .find(|s| s.notes.iter().any(|n| new.is_scale_tone(n.tpc) && !old.is_scale_tone(n.tpc)));
    first.map_or(0.0, |s| -((now - s.start.max(from)) as f32))
}
