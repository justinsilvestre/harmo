//! Holding hypotheses by evidence rather than score: every hypothesis proposed is kept unless the notes
//! contradict its chord, and a safety stop guards the running time.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::model::{ChordSegment, HeldBass};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::chord::ChordsHeard;
use crate::engine::search::onward::{Readers, area_length};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::rules::chord::contradiction::points_to_new_chord;
use crate::rules::chord::contradiction::{
    Contradiction, SUPPORT_MEMBERS, contradiction as figure_contradiction, is_unstated, is_unsupported,
    leaves_unanswered_anticipation, states_no_chord,
};
use crate::rules::chord::fit::contradiction;
use crate::rules::chord::nonchord_tone::{NoteLine, nonchord_kind};
use crate::rules::key::held::departure::key_before_read;
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// How the notes are tested for contradicting a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContradictionTest {
    /// Nothing contradicts a chord.
    None,
    /// A note outside the chord contradicts it unless it is a nonchord tone of a kind the sources name.
    ByKind,
    /// The strict test of the fit trial (`chord::fit::contradiction`).
    Strict,
    /// The test by kind, judged as the segment goes on: a note outside the chord that follows another within
    /// the segment contradicts it too (`chord::contradiction`).
    ByFigure,
}

impl ContradictionTest {
    pub fn from_setting(value: u8) -> ContradictionTest {
        match value {
            0 => ContradictionTest::None,
            1 => ContradictionTest::ByKind,
            3 => ContradictionTest::ByFigure,
            _ => ContradictionTest::Strict,
        }
    }

    pub fn setting(self) -> u8 {
        match self {
            ContradictionTest::None => 0,
            ContradictionTest::ByKind => 1,
            ContradictionTest::Strict => 2,
            ContradictionTest::ByFigure => 3,
        }
    }
}

/// A time the safety stop cut what the search held after a slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SafetyStop {
    pub slice: usize,
    /// How many hypotheses the search would have held.
    pub held: usize,
}

/// How many pending hypotheses each test ruled out at a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuledOut {
    /// Those whose chord the notes contradict.
    pub contradicted: usize,
    /// Those that open a new chord where the notes do not point away from the chord held (`Config::chord_entry`).
    pub no_chord_entry: usize,
}

/// Keeps every pending hypothesis whose chord the slice's notes do not contradict. Where more remain than the
/// safety stop allows, keeps the best-scoring up to it and returns the stop.
/// Also returns how many each test ruled out.
/// With the listener state's chord conditions heard (`heard`), they take the place of the contradiction test
/// and of chord entry.
pub fn hold_by_evidence(
    pending: &Pending,
    moment: &Moment,
    (config, rules): (&Config, &RuleSet),
    heard: Option<&ChordsHeard>,
) -> (Vec<PendingKeyHypothesis>, Option<SafetyStop>, RuledOut) {
    let test = ContradictionTest::from_setting(config.contradiction_test);
    let mut judged: HashMap<(Chord, Option<HeldBass>, u32), bool> = HashMap::new();
    let mut lines: HashMap<usize, NoteLine> = HashMap::new();
    let mut is_contradicted = |segment: &ChordSegment| {
        let is_opening = segment.start as usize == moment.index;
        *judged
            .entry((segment.chord, segment.held_bass, segment.start))
            .or_insert_with(|| contradicts(moment, segment, is_opening, test, &mut lines))
    };
    let mut entries: HashMap<Chord, bool> = HashMap::new();
    let mut enters = |h: &PendingKeyHypothesis| {
        let opens = pending.chord.get(h.reads).unit.start as usize == moment.index;
        if !opens || h.previous == crate::engine::model::KeyHypothesisId::NONE {
            return true;
        }
        let before = moment.layers.segment(h.previous).heard.chord;
        *entries.entry(before).or_insert_with(|| points_to_new_chord(moment.slices, moment.index, before))
    };
    let mut ruled = RuledOut::default();
    let mut kept: Vec<(f32, PendingKeyHypothesis)> = Vec::new();
    let figure_grounds = heard.is_some() && is_on(Alternative::FigureGrounds);
    let mut by_figure: HashMap<(Chord, Option<HeldBass>, u32), bool> = HashMap::new();
    let mut is_ruled = |h: &PendingKeyHypothesis| match heard {
        Some(heard) => {
            let segment = &pending.chord.get(h.reads).unit;
            heard.ruled[h.reads.0 as usize].is_some()
                || figure_grounds
                    && *by_figure
                        .entry((segment.chord, segment.held_bass, segment.start))
                        .or_insert_with(|| contradicts_by_other_grounds(moment, segment))
        }
        None => test != ContradictionTest::None && is_contradicted(&pending.chord.get(h.reads).unit),
    };
    let mut enters = |h: &PendingKeyHypothesis| match heard {
        Some(heard) => {
            let segment = &pending.chord.get(h.reads).unit;
            segment.start as usize != moment.index
                || heard.enters(moment, h, segment.chord) && !repeats_reading(moment, h, segment.chord)
        }
        None => enters(h),
    };
    for h in &pending.key.hypotheses {
        if is_ruled(h) {
            ruled.contradicted += 1;
        } else if config.chord_entry && !enters(h) {
            ruled.no_chord_entry += 1;
        } else {
            kept.push((pending.score(h), *h));
        }
    }
    if std::env::var_os("HARMO_EVIDENCE_TRACE").is_some() {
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
            kept.iter().map(|(_, h)| f(&segment(h))).collect::<std::collections::HashSet<u64>>().len()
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
        trace_histories(pending, moment, &kept, &Readers::of(rules));
        if std::env::var("HARMO_EVIDENCE_TRACE").is_ok_and(|v| v == "2") {
            let mut segments: Vec<String> = kept
                .iter()
                .map(|(_, h)| {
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
    let stop = (config.safety_stop > 0 && kept.len() > config.safety_stop)
        .then_some(SafetyStop { slice: moment.index, held: kept.len() });
    kept.sort_by(|a, b| b.0.total_cmp(&a.0));
    if stop.is_some() {
        kept.truncate(config.safety_stop);
    }
    (kept.into_iter().map(|(_, h)| h).collect(), stop, ruled)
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

/// Reports whether a note judged at the moment's slice contradicts the segment's chord: every note sounding
/// where the segment opens, and the notes struck later.
fn contradicts(
    moment: &Moment,
    segment: &ChordSegment,
    is_opening: bool,
    test: ContradictionTest,
    lines: &mut HashMap<usize, NoteLine>,
) -> bool {
    let context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    if test == ContradictionTest::ByFigure && states_no_chord(moment.slices, moment.index) {
        return false;
    }
    if test == ContradictionTest::ByFigure
        && (is_unsupported(&context, SUPPORT_MEMBERS) || is_unstated(&context, segment.start as usize))
    {
        return true;
    }
    if test == ContradictionTest::ByFigure
        && context
            .slice
            .notes
            .iter()
            .any(|note| leaves_unanswered_anticipation(&context, segment.start as usize, note))
    {
        return true;
    }
    let notes = context.slice.notes.iter().enumerate();
    let judged = notes.filter(|(_, note)| is_opening || note.attacked);
    let outside = judged.filter(|(_, note)| segment.chord.member_index_enharmonic(note.tpc).is_none());
    for (index, note) in outside {
        let contradicted = match test {
            ContradictionTest::None => false,
            ContradictionTest::Strict => contradiction(&context, note).is_some(),
            ContradictionTest::ByKind => {
                let line =
                    lines.entry(index).or_insert_with(|| NoteLine::of(moment.slices, moment.index, note));
                nonchord_kind(&context, line).is_none()
            }
            ContradictionTest::ByFigure => {
                let line =
                    lines.entry(index).or_insert_with(|| NoteLine::of(moment.slices, moment.index, note));
                figure_contradiction(&context, segment.start as usize, line, nonchord_kind(&context, line))
                    .is_some()
            }
        };
        if contradicted {
            return true;
        }
    }
    false
}

/// Prints, per reading held from a given start, how many distinct values each part of the key memory takes
/// among the hypotheses that hold it.
pub fn trace_histories(
    pending: &Pending,
    moment: &Moment,
    kept: &[(f32, PendingKeyHypothesis)],
    readers: &Readers,
) {
    use crate::engine::model::KeyHypothesisId;
    use std::collections::HashSet;
    let layers = moment.layers;
    let memory_of = |h: &PendingKeyHypothesis| {
        if h.parent == KeyHypothesisId::NONE {
            return None;
        }
        let segment = pending.segment(h);
        Some(if h.parent == h.previous {
            let left = layers.segment(h.parent);
            layers
                .key_memory
                .get(h.parent)
                .after(&left, moment.slices)
                .entering(h.unit.key, segment.heard.start)
        } else {
            *layers.key_memory.get(h.parent)
        })
    };
    let mut groups: HashMap<String, Vec<[String; 6]>> = HashMap::new();
    let mut status: HashMap<&str, (usize, HashSet<String>)> = HashMap::new();
    for (_, h) in kept {
        let Some(memory) = memory_of(h) else { continue };
        let held = memory.held;
        let borne =
            held.own_chord_heard || held.tonic_arrival.is_some_and(|l| l >= 3) || held.six_four.is_some();
        let name = match (held.before.is_some(), borne) {
            (false, _) => "opening area",
            (true, true) => "entered, borne out",
            (true, false) => "entered, unborne",
        };
        let entry = status.entry(name).or_default();
        entry.0 += 1;
        entry.1.insert(held.key.name());
    }
    let mut names: Vec<_> = status.iter().collect();
    names.sort_by_key(|(n, _)| **n);
    let text: Vec<String> = names
        .iter()
        .map(|(n, (count, keys))| {
            let mut keys: Vec<_> = keys.iter().cloned().collect();
            keys.sort();
            format!("{n}: {count} held, {} keys [{}]", keys.len(), keys.join(" "))
        })
        .collect();
    eprintln!("  key status: {}", text.join("; "));
    for (_, h) in kept {
        let Some(memory) = memory_of(h) else { continue };
        let segment = pending.segment(h);
        let held = memory.held;
        let (borne, before) =
            key_before_read(&memory, (segment.heard.start, segment.heard.chord), &readers.departure);
        let parts = [
            format!("{:?}", before),
            format!("{:?}", readers.area_length.then(|| area_length(&memory))),
            format!("{:?}", (memory.open.dominant.is_some(), memory.open.six_four.is_some())),
            format!("{:?}", (held.tonic_heard, held.cadence.map(|c| c.level), borne, held.opens_piece)),
            format!("{:?}", moment.slices[held.start as usize].phrase == moment.slice().phrase),
            format!("{:?}", h.parent == h.previous),
        ];
        let key = format!(
            "{:?}",
            (
                segment.heard.chord,
                segment.heard.bass_tpc(),
                segment.function,
                segment.heard.start,
                segment.heard.held_bass
            )
        );
        groups.entry(key).or_default().push(parts);
    }
    if groups.is_empty() {
        return;
    }
    let mut sums = [0usize; 8];
    for members in groups.values() {
        for part in 0..6 {
            sums[part] += members.iter().map(|m| &m[part]).collect::<HashSet<_>>().len();
        }
        sums[6] += members.iter().map(|m| &m[..5]).collect::<HashSet<_>>().len();
        let without_length = |m: &[String; 6]| (m[0].clone(), m[2].clone(), m[3].clone(), m[4].clone());
        sums[7] += members.iter().map(without_length).collect::<HashSet<_>>().len();
    }
    let restating = kept
        .iter()
        .filter(|(_, h)| {
            let previous = if h.parent == h.previous { h.parent } else { h.previous };
            previous != KeyHypothesisId::NONE
                && layers.segment(previous).label() == pending.segment(h).label()
        })
        .count();
    eprintln!("  restating the label of the segment before: {restating} of {}", kept.len());
    let n = groups.len() as f64;
    eprintln!(
        "  per reading held (incl. start and held bass), {:.0} groups, {:.1} hypotheses each: distinct key before {:.1}, area length {:.1}, open items {:.1}, tonic/cadence/borne {:.1}, phrase {:.1}; memory states {:.1}, without area length {:.1}",
        n,
        kept.len() as f64 / n,
        sums[0] as f64 / n,
        sums[1] as f64 / n,
        sums[2] as f64 / n,
        sums[3] as f64 / n,
        sums[4] as f64 / n,
        sums[6] as f64 / n,
        sums[7] as f64 / n,
    );
}

/// Reports whether a hypothesis that opens a segment opens it on the reading of the segment it opens after: the
/// same chord named alike. Such a segment is no reading entering (principle 1 of docs/design/listener-state.md):
/// the extension of the segment before holds the same reading, and what a new segment would begin, another
/// member in the bass, is an answer held within it (`search::listener::bass`), as where the chord began is no
/// part of the state. A chord that a contradiction rules out does not enter again by beginning anew.
fn repeats_reading(moment: &Moment, h: &PendingKeyHypothesis, chord: Chord) -> bool {
    use crate::engine::model::KeyHypothesisId;
    if h.previous == KeyHypothesisId::NONE {
        return false;
    }
    let before = moment.layers.segment(h.previous);
    before.heard.chord == chord && before.function == h.unit
}
