//! Holding hypotheses by evidence: every hypothesis proposed is kept unless the listener state's chord conditions
//! rule out its chord, or it opens a new chord where the notes do not point away from the chord held.

use crate::engine::moment::Moment;
use crate::engine::search::listener::chord::ChordsHeard;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};

/// How many pending hypotheses each test ruled out at a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuledOut {
    /// Those whose chord the notes rule out.
    pub contradicted: usize,
    /// Those that open a new chord where the notes do not point away from the chord held.
    pub no_chord_entry: usize,
}

/// Keeps every pending hypothesis whose chord the listener state's chord conditions (`heard`) do not rule out
/// and that opens no new chord where the notes do not point away from the chord held.
/// Also returns how many each test ruled out.
pub fn hold_by_evidence(
    pending: &Pending,
    moment: &Moment,
    heard: &ChordsHeard,
) -> (Vec<PendingKeyHypothesis>, RuledOut) {
    let mut ruled = RuledOut::default();
    let mut kept: Vec<PendingKeyHypothesis> = Vec::new();
    let is_ruled = |h: &PendingKeyHypothesis| heard.ruled[h.reads.0 as usize].is_some();
    let enters = |h: &PendingKeyHypothesis| {
        let chord_hypothesis = pending.chord.get(h.reads);
        let segment = &chord_hypothesis.unit;
        if segment.start as usize != moment.index {
            return true;
        }
        let unheard = chord_hypothesis.parent != crate::engine::model::ChordHypothesisId::NONE
            && moment.layers.chord.get(chord_hypothesis.parent).unit.listening.unheard;
        // No chord is held after a chord carried unheard, so none needs the notes to point away from it.
        unheard || heard.enters(moment, h, segment.chord)
    };
    for h in &pending.key.hypotheses {
        if is_ruled(h) {
            ruled.contradicted += 1;
        } else if !enters(h) {
            ruled.no_chord_entry += 1;
        } else {
            kept.push(*h);
        }
    }
    if std::env::var_os("HARMO_EVIDENCE_TRACE").is_some() {
        trace(pending, moment, &kept);
    }
    (kept, ruled)
}

/// Prints how many hypotheses were proposed and kept at the moment's slice, and how many distinct chords, keys,
/// readings and segment starts those kept hold.
fn trace(pending: &Pending, moment: &Moment, kept: &[PendingKeyHypothesis]) {
    let extended = pending.key.hypotheses.iter().filter(|h| h.parent != h.previous).count();
    eprintln!(
        "slice {} at {:.2}: proposed {} ({} extended, {} opened), {} chord hypotheses, kept {}",
        moment.index,
        moment.slice().start,
        pending.key.hypotheses.len(),
        extended,
        pending.key.hypotheses.len() - extended,
        pending.chord.hypotheses.len(),
        kept.len()
    );
    let segment = |h: &PendingKeyHypothesis| pending.segment(h);
    let count = |f: &dyn Fn(&crate::engine::model::KeySegment) -> u64| {
        kept.iter().map(|h| f(&segment(h))).collect::<std::collections::HashSet<u64>>().len()
    };
    let hash = |v: &dyn std::fmt::Debug| {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        format!("{v:?}").hash(&mut hasher);
        hasher.finish()
    };
    eprintln!(
        "  composition: chords {}, chords with bass {}, keys {}, readings {}, segment starts {}, chord segments (chord, bass, start) {}, readings with start {}",
        count(&|s| hash(&s.heard.chord)),
        count(&|s| hash(&(s.heard.chord, s.heard.bass_tpc()))),
        count(&|s| hash(&s.function.key)),
        count(&|s| hash(&(s.heard.chord, s.heard.bass_tpc(), s.function))),
        count(&|s| hash(&s.heard.start)),
        count(&|s| hash(&(s.heard.chord, s.heard.bass_tpc(), s.heard.start))),
        count(&|s| hash(&(s.heard.chord, s.heard.bass_tpc(), s.function, s.heard.start))),
    );
    if std::env::var("HARMO_EVIDENCE_TRACE").is_ok_and(|v| v == "2") {
        let mut segments: Vec<String> = kept
            .iter()
            .map(|h| {
                let s = segment(h);
                format!("{:?}@{}", s.heard.chord, moment.slices[s.heard.start as usize].start)
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        segments.sort();
        eprintln!("  segments held: {}", segments.join(" "));
    }
}
