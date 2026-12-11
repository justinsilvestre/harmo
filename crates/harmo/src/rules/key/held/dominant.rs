//! A round 22 trial, off by default: a dominant held at length as evidence for the key it is the
//! dominant of, rather than for a modulation to the dominant key.

use crate::engine::key::contexts::KeySliceContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::pitch::Tpc;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};

pub const RULES: &[Rule] = &[Rule {
    id: "key.held_dominant",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer to hear a dominant held at length as the dominant of the key, not as the tonic \
              of the dominant key. Each slice earns its duration in a key when the music over the \
              last `length` quarter notes, up to the slice's end, spells that key's dominant triad or \
              seventh chord: its root and third sound, and slices with other notes fill no more than \
              `tolerance` of the stretch. The rule reads only the notes, whatever chord a hypothesis \
              names, and nothing after the slice. Off by default (round 22 trial).",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 38 (after a half cadence, a standing on the dominant prolongs dominant harmony)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 147 (the half cadence, an unstable or progressive cadence, ends with a V chord)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[LENGTH, TOLERANCE],
    hooks: &[Hook::Key(KeyHook::Slice(held_dominant))],
}];

const LENGTH: Param = Param {
    index: 0,
    name: "length",
    default: 4.0,
    unit: "quarter notes",
    provenance: "chosen: round 22 trial (2, 4 and 8 measured)",
};

const TOLERANCE: Param = Param {
    index: 1,
    name: "tolerance",
    default: 0.25,
    unit: "share of the stretch",
    provenance: "chosen: round 22 trial",
};

fn held_dominant(context: &KeySliceContext, params: &[f64]) -> f32 {
    let (length, tolerance) = (LENGTH.read(params), TOLERANCE.read(params));
    let root = context.reading.function.key.tonic + 1;
    let members: [Tpc; 4] = [root, root + 4, root + 1, root - 2];
    let end = context.slice.start + context.slice.duration;
    let from = end - context.slice.duration.max(length);
    let (mut foreign, mut total) = (0.0, 0.0);
    let (mut heard_root, mut heard_third) = (false, false);
    for slice in context.slices[..=context.index].iter().rev() {
        let overlap = (slice.start + slice.duration).min(end) - slice.start.max(from);
        if overlap <= 0.0 {
            break;
        }
        total += overlap;
        if slice.notes.iter().any(|n| !members.contains(&n.tpc)) {
            foreign += overlap;
        }
        heard_root |= slice.notes.iter().any(|n| n.tpc == root);
        heard_third |= slice.notes.iter().any(|n| n.tpc == root + 4);
    }
    let spans = total + 1e-6 >= length.min(end);
    if spans && heard_root && heard_third && foreign <= tolerance * total {
        context.slice.duration as f32
    } else {
        0.0
    }
}
