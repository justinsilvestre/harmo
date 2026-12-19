//! Holding hypotheses by evidence: every hypothesis proposed is kept unless the listener state's chord conditions
//! rule out its chord, or it opens a new chord where the notes do not point away from the chord held.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::model::{ChordSegment, HeldBass};
use crate::engine::moment::Moment;
use crate::engine::search::Config;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::chord::ChordsHeard;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::rules::chord::contradiction::{
    Contradiction, SUPPORT_MEMBERS, contradiction as figure_contradiction, is_unsupported, states_no_chord,
};
use crate::rules::chord::nonchord_tone::{NoteLine, nonchord_kind};
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// How many pending hypotheses each test ruled out at a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuledOut {
    /// Those whose chord the notes rule out.
    pub contradicted: usize,
    /// Those that open a new chord where the notes do not point away from the chord held (`Config::chord_entry`).
    pub no_chord_entry: usize,
}

/// Keeps every pending hypothesis whose chord the listener state's chord conditions (`heard`) do not rule out
/// and, with `Config::chord_entry`, that opens no new chord where the notes do not point away from the chord held.
/// Also returns how many each test ruled out.
pub fn hold_by_evidence(
    pending: &Pending,
    moment: &Moment,
    config: &Config,
    heard: &ChordsHeard,
) -> (Vec<PendingKeyHypothesis>, RuledOut) {
    let mut ruled = RuledOut::default();
    let mut kept: Vec<PendingKeyHypothesis> = Vec::new();
    let figure_grounds = is_on(Alternative::FigureGrounds);
    let mut by_figure: HashMap<(Chord, Option<HeldBass>, u32), bool> = HashMap::new();
    let mut is_ruled = |h: &PendingKeyHypothesis| {
        let segment = &pending.chord.get(h.reads).unit;
        heard.ruled[h.reads.0 as usize].is_some()
            || figure_grounds
                && *by_figure
                    .entry((segment.chord, segment.held_bass, segment.start))
                    .or_insert_with(|| contradicts_by_other_grounds(moment, segment))
    };
    let rehearing = super::listener::rehear::level() >= 2;
    let mut goes_on: HashMap<crate::engine::model::ChordHypothesisId, bool> = HashMap::new();
    if rehearing {
        for (i, hypothesis) in pending.chord.hypotheses.iter().enumerate() {
            if hypothesis.unit.start as usize != moment.index {
                *goes_on.entry(hypothesis.parent).or_insert(false) |= heard.ruled[i].is_none();
            }
        }
    }
    let enters = |h: &PendingKeyHypothesis| {
        let chord_hypothesis = pending.chord.get(h.reads);
        let segment = &chord_hypothesis.unit;
        if segment.start as usize != moment.index {
            return true;
        }
        let unheard = chord_hypothesis.parent != crate::engine::model::ChordHypothesisId::NONE
            && moment.layers.chord.get(chord_hypothesis.parent).unit.listening.unheard;
        if unheard {
            // No chord is held after a chord carried unheard, so none needs the notes to point away from it.
            return true;
        }
        let rehears = rehearing && goes_on.get(&chord_hypothesis.parent) == Some(&false);
        if rehears && super::listener::fires::is_on() && !heard.enters(moment, h, segment.chord) {
            let at = moment.slice().start;
            super::listener::fires::print("rehear_entry", at, at, Some(h.unit.key));
        }
        rehears || heard.enters(moment, h, segment.chord)
    };
    for h in &pending.key.hypotheses {
        if is_ruled(h) {
            ruled.contradicted += 1;
        } else if config.chord_entry && !enters(h) {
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

/// Reports whether the test by figure rules the segment's chord out on a ground the listener state's conditions
/// leave out, since the design names none (a trial of decision 10's alternative): the notes leave the chord
/// without support, or a note outside it follows another within its segment.
fn contradicts_by_other_grounds(moment: &Moment, segment: &ChordSegment) -> bool {
    let is_opening = segment.start as usize == moment.index;
    let context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    if states_no_chord(moment.slices, moment.index) {
        return false;
    }
    if is_unsupported(&context, SUPPORT_MEMBERS) {
        return true;
    }
    let notes = context.slice.notes.iter().filter(|note| is_opening || note.attacked);
    let mut outside = notes.filter(|note| segment.chord.member_index_enharmonic(note.tpc).is_none());
    outside.any(|note| {
        let line = NoteLine::of(moment.slices, moment.index, note);
        let kind = nonchord_kind(&context, &line);
        figure_contradiction(&context, segment.start as usize, &line, kind)
            == Some(Contradiction::DecoratesDecoration)
    })
}
