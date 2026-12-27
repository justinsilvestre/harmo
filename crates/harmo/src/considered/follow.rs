//! Follows the readings of a moment through the search: how the chord of each came in, in its key, and whether the
//! interpretations with it go on until its readings are offered.

use super::{Passed, Step, Stop, Stopped};
use crate::engine::decision::Reason;
use crate::engine::model::KeyHypothesisId;
use crate::engine::parents::opens::KeptOut;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::decisions::{DropReason, Dropped, SliceDecisions};
use crate::heard::Heard;
use crate::theory::label::Label;

/// The way of one chord in one key, over whatever bass: the steps it passed, and where it stopped, if it did.
pub struct Path {
    /// The first reading of it found.
    pub reading: Label,
    pub passed: Vec<Passed>,
    pub stopped: Option<Stop>,
}

/// Whether two readings name the same chord in the same key, over whatever bass.
pub fn same_chord(a: &Label, b: &Label) -> bool {
    (a.key, a.tonicized, a.root, a.quality) == (b.key, b.tonicized, b.root, b.quality)
}

/// Returns the path of each chord in each key considered at the moment: those held after its slice, those dropped there,
/// those named in a key brought in later, and those that no interpretation let begin.
pub fn paths(heard: &Heard, rules: &RuleSet) -> Vec<Path> {
    let decisions = heard.decisions(heard.now());
    let mut paths = followed(heard, rules);
    for dropped in &decisions.dropped {
        if !paths.iter().any(|path| same_chord(&path.reading, &dropped.reading)) {
            paths.push(dropped_at_once(heard, rules, dropped.reading));
        }
    }
    for opening in &decisions.openings {
        let label = opening.label();
        if !paths.iter().any(|path| same_chord(&path.reading, &label)) {
            paths.extend(never_begun(heard, rules, label));
        }
    }
    paths
}

/// The stored interpretations of the slices from the moment's to the last heard.
fn stored(heard: &Heard, slice: usize) -> impl Iterator<Item = KeyHypothesisId> + use<> {
    let first = slice.checked_sub(1).map_or(0, |before| heard.first_stored_after(before));
    (first..heard.first_stored_after(slice)).map(KeyHypothesisId::new)
}

/// A chord in a key that some interpretation gives the moment.
struct Named {
    reading: Label,
    /// The interpretation that ends the chord of the first interpretation found with it, or the moment's slice.
    first: KeyHypothesisId,
}

/// Which of the chords named each stored interpretation carries on, in its own history or in one that left the same state,
/// a bit for each.
struct Carried {
    words: usize,
    from: u32,
    bits: Vec<u64>,
}

impl Carried {
    fn of(&self, hypothesis: KeyHypothesisId) -> &[u64] {
        match hypothesis != KeyHypothesisId::NONE && hypothesis.0 >= self.from {
            true => {
                let start = (hypothesis.0 - self.from) as usize * self.words;
                self.bits.get(start..start + self.words).unwrap_or_default()
            }
            false => &[],
        }
    }

    fn holds(&self, hypothesis: KeyHypothesisId, chord: usize) -> bool {
        self.of(hypothesis).get(chord / 64).is_some_and(|word| word >> (chord % 64) & 1 == 1)
    }

    /// Adds the next interpretation stored, with its own chord and those of the interpretations before it.
    fn push(&mut self, own: Option<usize>, before: impl Iterator<Item = KeyHypothesisId>) {
        let mut bits = vec![0u64; self.words];
        for hypothesis in before {
            bits.iter_mut().zip(self.of(hypothesis)).for_each(|(bit, word)| *bit |= word);
        }
        if let Some(chord) = own {
            bits[chord / 64] |= 1 << (chord % 64);
        }
        self.bits.extend(bits);
    }
}

/// The chords that the interpretations stored from the moment's slice to the last heard give the moment, each followed along
/// every way on.
pub struct Followed {
    now: usize,
    named: Vec<Named>,
    /// For each slice from the moment's, the interpretations stored, each with the place in `named` of its own chord.
    own: Vec<Vec<(KeyHypothesisId, Option<usize>)>>,
    carried: Carried,
}

impl Followed {
    pub fn of(heard: &Heard) -> Followed {
        let (now, last) = (heard.now(), heard.last());
        let mut named: Vec<Named> = Vec::new();
        let mut place_of = |hypothesis: KeyHypothesisId| {
            let first = at_moment(heard, hypothesis)?;
            let reading = heard.segment(first).label();
            let known = named.iter().position(|other| same_chord(&other.reading, &reading));
            Some(known.unwrap_or_else(|| {
                named.push(Named { reading, first });
                named.len() - 1
            }))
        };
        let own: Vec<Vec<(KeyHypothesisId, Option<usize>)>> =
            (now..=last).map(|slice| stored(heard, slice).map(|h| (h, place_of(h))).collect()).collect();
        let from = own[0].first().map_or(0, |(h, _)| h.0);
        let mut carried = Carried { words: named.len().div_ceil(64), from, bits: Vec::new() };
        for &(hypothesis, own) in own.iter().flatten() {
            let before =
                std::iter::once(heard.parent_of(hypothesis)).chain(heard.merged().pasts_of(hypothesis));
            carried.push(own, before);
        }
        Followed { now, named, own, carried }
    }

    /// The place of a reading's chord in its key among those given, over whatever bass.
    pub fn place(&self, reading: &Label) -> Option<usize> {
        self.named.iter().position(|named| same_chord(&named.reading, reading))
    }

    /// The interpretations stored at a slice that carry a chord, on their own way or on one merged into it.
    pub fn carrying(&self, slice: usize, chord: usize) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        let stored = self.own[slice - self.now].iter().map(|(h, _)| *h);
        stored.filter(move |&h| self.carried.holds(h, chord))
    }

    /// The interpretations stored at a slice that give the moment a chord on their own way.
    pub fn giving(&self, slice: usize, chord: usize) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        self.own[slice - self.now].iter().filter(move |(_, own)| *own == Some(chord)).map(|(h, _)| *h)
    }

    /// The slice at which the last interpretation carrying a chord was dropped, where none carries it on to the last heard.
    pub fn lost(&self, chord: usize) -> Option<usize> {
        let last = self.now + self.own.len() - 1;
        let is_carried = |slice: usize| self.carrying(slice, chord).next().is_some();
        let lost = || (self.now + 1..=last).rev().find(|&s| !is_carried(s) && is_carried(s - 1));
        if is_carried(last) { None } else { lost() }
    }

    /// Whether an interpretation dropped would have carried a chord on.
    pub fn ends(&self, dropped: &Dropped, chord: usize) -> bool {
        let mut before = std::iter::once(&dropped.parent).chain(dropped.merged.iter());
        before.any(|&h| self.carried.holds(h, chord))
    }
}

/// The interpretation on the way to one given that ends in the chord it gives the moment.
pub fn at_moment(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<KeyHypothesisId> {
    heard.path_back(hypothesis).find(|&h| heard.segment(h).heard.start as usize <= heard.now())
}

/// Returns the paths of the chords that an interpretation gives the moment, there or once a key brought in names it.
fn followed(heard: &Heard, rules: &RuleSet) -> Vec<Path> {
    let (now, last) = (heard.now(), heard.last());
    let followed = Followed::of(heard);
    let path = |(chord, named): (usize, &Named)| {
        let first = first_with_chord(heard, &named.reading).unwrap_or(named.first);
        let since = Some(heard.segment(first).heard.start as usize).filter(|&start| start < now);
        let mut passed = vec![suggested(heard, rules, (named.reading, since)), let_in(heard, first)];
        let stopped = followed.lost(chord).map(|slice| {
            let dropped = heard.decisions(slice).dropped.iter().filter(|d| followed.ends(d, chord));
            stop(most(dropped), slice)
        });
        if stopped.is_none() {
            let of = stored(heard, last).count();
            passed.push(Passed::Survives { held: followed.carrying(last, chord).count(), of });
        }
        Path { reading: named.reading, passed, stopped }
    };
    followed.named.iter().enumerate().map(path).collect()
}

/// Of the interpretations held after the moment's slice that give it the chord of a reading in its key, returns the one that
/// began the chord first: the one whose reasons the table gives. Where none gives it there, returns the first to name the chord
/// so once a key brought in while it sounds does.
pub fn first_with_chord(heard: &Heard, reading: &Label) -> Option<KeyHypothesisId> {
    let start = |hypothesis: KeyHypothesisId| heard.segment(hypothesis).heard.start as usize;
    let has_chord = |&hypothesis: &KeyHypothesisId| same_chord(&heard.segment(hypothesis).label(), reading);
    let at_moment = stored(heard, heard.now()).filter(has_chord).min_by_key(|&hypothesis| start(hypothesis));
    let still_sounding = |slice: usize| stored(heard, slice).filter(|&h| start(h) <= heard.now());
    let later = || {
        let slices = (heard.now() + 1..=heard.last()).map(|slice| still_sounding(slice).peekable());
        let mut slices = slices.map_while(|mut held| held.peek().is_some().then_some(held));
        slices.find_map(|mut held| held.find(has_chord))
    };
    at_moment.or_else(later)
}

/// Why the chord that an interpretation ends in began, in the key it is named in.
pub fn let_in(heard: &Heard, hypothesis: KeyHypothesisId) -> Passed {
    let why = heard.let_in(hypothesis);
    Passed::LetIn { why, at: heard.slice_of(why.at) }
}

/// The rules that suggest a chord at the moment, with the slice before it since which an interpretation holds it, if one
/// does.
fn suggested(heard: &Heard, rules: &RuleSet, (reading, since): (Label, Option<usize>)) -> Passed {
    let suggested =
        heard.decisions(heard.now()).suggested.iter().find(|(chord, _)| *chord == reading.chord());
    Passed::Suggested { by: suggested.map(|(_, by)| rules.chord.ids_of(*by)).unwrap_or_default(), since }
}

/// The path of a chord that every interpretation proposed with it loses at the moment itself.
fn dropped_at_once(heard: &Heard, rules: &RuleSet, reading: Label) -> Path {
    let now = heard.now();
    let dropped = heard.decisions(now).dropped.iter().filter(|d| same_chord(&d.reading, &reading));
    let since = dropped.clone().map(|d| d.start).min().filter(|&start| start < now);
    let mut passed = vec![suggested(heard, rules, (reading, since))];
    let gone_on =
        dropped.clone().filter(|d| d.start < now).min_by_key(|d| d.start).map(|d| let_in(heard, d.parent));
    passed.extend(gone_on.or_else(|| opens(heard.decisions(now), &reading)));
    let stopped = Some(stop(most(dropped), now));
    Path { reading, passed, stopped }
}

/// Why a chord that begins at the moment in its key may begin there.
fn opens(decisions: &SliceDecisions, reading: &Label) -> Option<Passed> {
    let its = decisions.openings.iter().filter(|opening| same_chord(&opening.label(), reading));
    its.filter_map(|opening| opening.first).next().map(Passed::Opens)
}

/// The path of a chord in a key that no interpretation held before the moment lets begin, for the reason that kept it out
/// after the most of them.
fn never_begun(heard: &Heard, rules: &RuleSet, reading: Label) -> Option<Path> {
    let now = heard.now();
    let decisions: &SliceDecisions = heard.decisions(now);
    let its = decisions.openings.iter().filter(|opening| same_chord(&opening.label(), &reading));
    let kept_out = its.flat_map(|opening| opening.kept_out.iter().copied());
    let why: KeptOut = kept_out.max_by_key(|(_, count)| *count)?.0;
    let stopped = Some(Stop { step: Step::LetIn, slice: now, why: Stopped::KeptOut(why) });
    Some(Path { reading, passed: vec![suggested(heard, rules, (reading, None))], stopped })
}

fn stop(why: Option<(DropReason, Label)>, slice: usize) -> Stop {
    Stop {
        step: Step::Survives,
        slice,
        why: why.map_or(Stopped::NotGiven, |(why, reading)| Stopped::Dropped(why, reading)),
    }
}

/// The reason given most often: of the rule that dropped the most, the reason that it gave most, with the last chord of the first
/// interpretation that it dropped. Reasons told by the same note are one (`DropReason::told_by`), and the first is returned.
fn most<'d>(dropped: impl Iterator<Item = &'d Dropped>) -> Option<(DropReason, Label)> {
    let mut counts: Vec<((DropReason, Label), usize)> = Vec::new();
    for &Dropped { why, reading, .. } in dropped {
        match counts.iter_mut().find(|((other, _), _)| other.told_by() == why.told_by()) {
            Some((_, count)) => *count += 1,
            None => counts.push(((why, reading), 1)),
        }
    }
    let of_rule =
        |rule: &str| counts.iter().filter(|((why, _), _)| why.rule() == rule).map(|(_, n)| n).sum::<usize>();
    counts.iter().max_by_key(|((why, _), count)| (of_rule(why.rule()), *count)).map(|(why, _)| *why)
}
