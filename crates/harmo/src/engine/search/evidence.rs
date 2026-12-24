//! Holding hypotheses by evidence: every hypothesis proposed is kept unless the listener state's chord conditions
//! rule out its chord, or it opens a new chord where the notes do not point away from the chord held. Where that would
//! leave none, each chord held goes on (`go_on`).

use crate::engine::chord::listening::ChordListening;
use crate::engine::decision::{Decided, Reason};
use crate::engine::layers::reasons::Began;
use crate::engine::moment::Moment;
use crate::engine::search::listener::chord::{ChordsHeard, NoEntry, all_ruling_segment};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::rules::chord::condition::RuledBy;

/// Why a hypothesis proposed goes on by its chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fits {
    /// It goes on with its chord, which the notes do not rule out.
    GoesOn,
    /// Its new chord enters.
    Begins(Began),
    /// The notes fit no chord that any hypothesis holds or could hear begin, so it goes on with the chord it holds.
    NothingFits,
}

impl Fits {
    /// Why its chord began, where it began at the slice.
    pub fn began(self) -> Option<Began> {
        match self {
            Fits::Begins(began) => Some(began),
            Fits::GoesOn | Fits::NothingFits => None,
        }
    }
}

/// Why a hypothesis proposed is dropped by its chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contradicted {
    /// The notes rule its chord out.
    Ruled(RuledBy),
    /// Its new chord does not enter.
    NoEntry(NoEntry),
}

impl Reason for Contradicted {
    fn rule(&self) -> &'static str {
        match self {
            Contradicted::Ruled(by) => by.rule(),
            Contradicted::NoEntry(why) => why.rule(),
        }
    }
}

/// What was decided of the hypotheses proposed at a slice, by their chords.
pub type ByEvidence = Decided<PendingKeyHypothesis, Fits, Contradicted>;

/// Keeps every pending hypothesis whose chord the listener state's chord conditions (`heard`) do not rule out
/// and that opens no new chord where the notes do not point away from the chord held.
pub fn hold_by_evidence(pending: &mut Pending, moment: &Moment, heard: &ChordsHeard) -> ByEvidence {
    let mut why_opened = pending.why_opened();
    let decided = Decided::each(pending.key.hypotheses.iter().copied(), |h| {
        let opened = why_opened.next().flatten();
        if let Some(by) = heard.ruled[h.reads.0 as usize] {
            return Err(Contradicted::Ruled(by));
        }
        let Some((by, opens)) = opened else { return Ok(Fits::GoesOn) };
        let chord = pending.chord.get(h.reads).unit.chord;
        let enters = heard.enters(moment, h, chord).map_err(Contradicted::NoEntry)?;
        Ok(Fits::Begins(Began { by, opens, enters }))
    });
    drop(why_opened);
    let decided = match decided.kept.is_empty() {
        true => go_on(decided, pending, moment),
        false => decided,
    };
    if std::env::var_os("HARMO_EVIDENCE_TRACE").is_some() {
        print_kept(pending, moment, &decided.kept.iter().map(|(h, _)| *h).collect::<Vec<_>>());
    }
    decided
}

/// Returns every reason that drops a hypothesis by its chord, in the order in which `hold_by_evidence` tests for them,
/// for the trace.
pub fn all_contradicting(
    pending: &Pending,
    moment: &Moment,
    heard: &ChordsHeard,
    hypothesis: &PendingKeyHypothesis,
) -> Vec<Contradicted> {
    let segment = &pending.chord.get(hypothesis.reads).unit;
    let ruled = all_ruling_segment(moment, segment).into_iter().map(Contradicted::Ruled);
    if (segment.start as usize) < moment.index {
        return ruled.collect();
    }
    let stopping = heard.all_stopping(moment, hypothesis, segment.chord);
    ruled.chain(stopping.map(Contradicted::NoEntry)).collect()
}

/// Has every hypothesis held go on with its chord through the moment's slice, where the notes fit no chord that
/// any of them holds or could hear begin there (docs/design/listener-state.md, decision 58). The notes outside the chord
/// are taken as ornaments, as "any pitch may be treated as ornamental" (Temperley 2001, p. 153), so none of them is left
/// waiting to resolve. There is none at the first chord of the piece.
fn go_on(decided: ByEvidence, pending: &mut Pending, moment: &Moment) -> ByEvidence {
    let goes_on = |start: u32| (start as usize) < moment.index;
    for hypothesis in pending.chord.hypotheses.iter_mut().filter(|h| goes_on(h.unit.start)) {
        hypothesis.unit.listening = ChordListening::default();
    }
    let start = |h: &PendingKeyHypothesis| pending.chord.get(h.reads).unit.start;
    decided.or_else_keep(|h, _| goes_on(start(h)).then_some(Fits::NothingFits))
}

/// Prints how many hypotheses were proposed and kept at the moment's slice, and how many distinct chords, keys,
/// readings and segment starts those kept hold.
fn print_kept(pending: &Pending, moment: &Moment, kept: &[PendingKeyHypothesis]) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::decision::switch::without;
    use crate::engine::search::fixture::{at_each_slice, proposed};
    use crate::engine::search::listener::chord::hear_all;
    use std::collections::BTreeSet;

    #[test]
    fn a_chord_proposed_that_drops_out_gives_the_first_test_that_fails() {
        at_each_slice(|moment, held, rules| {
            let mut pending = proposed(moment, held, rules);
            let heard = hear_all(&mut pending, moment);
            for (h, why) in hold_by_evidence(&mut pending, moment, &heard).left_out {
                assert_eq!(all_contradicting(&pending, moment, &heard, &h).first(), Some(&why));
            }
        });
    }

    #[test]
    fn without_the_rule_named_a_chord_goes_on_or_another_reason_given_drops_it() {
        let id = |h: &PendingKeyHypothesis| (h.parent, h.previous, h.reads, h.unit);
        let mut seen = BTreeSet::new();
        at_each_slice(|moment, held, rules| {
            let mut first = proposed(moment, held, rules);
            let heard = hear_all(&mut first, moment);
            let left_out = hold_by_evidence(&mut first, moment, &heard).left_out;
            let named: BTreeSet<&str> = left_out.iter().map(|(_, why)| why.rule()).collect();
            for rule in named {
                let mut pending = proposed(moment, held, rules);
                let again = without(rule, || {
                    let heard = hear_all(&mut pending, moment);
                    hold_by_evidence(&mut pending, moment, &heard).left_out
                });
                for (h, why) in left_out.iter().filter(|(_, why)| why.rule() == rule) {
                    let every = all_contradicting(&first, moment, &heard, h);
                    let next = every.into_iter().find(|other| other.rule() != rule);
                    let found = again.iter().find(|(other, _)| id(other) == id(h)).map(|(_, why)| *why);
                    assert_eq!(found, next, "without {rule}, dropped by {why:?} before");
                }
                seen.insert(rule);
            }
        });
        assert!(seen.len() >= 5, "too few rules met: {seen:?}");
    }
}
