//! A reading offered is judged within a few of the readings of the piece it is offered from (`offered::ways`). Where all
//! of them can be listed, judging it within each gives the same verdicts.

use crate::common::{corpus_manifest, is_evidence_run, listener_setup};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offer::pool::{Futures, OfferPool};
use harmo::offers::offered::holders::offered_given_at;
use harmo::theory::label::Label;
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::offered::contexts::{HeldPaths, Offer, Path, first_frames};
use harmo_bench::offered::ways::Kept;
use harmo_bench::practical::tally::{OfferedVerdict, PieceExperts};
use harmo_bench::runner::{BenchPiece, EvalConfig, load_pieces, slice_values_by_frame};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};

/// Pieces of a few chords, many of whose ways can be listed. The more readings the search holds, the fewer pieces these are:
/// if too few readings are compared, name others here. `HARMO_WAYS_PIECES` names others, separated by commas.
const PIECES: [&str; 9] = [
    "textbooks-kostka-stefan-tonal-harmony-ex19-4",
    "textbooks-reger-max-modulation-14",
    "textbooks-reger-max-modulation-37",
    "textbooks-reger-max-modulation-58",
    "textbooks-reger-max-modulation-60",
    "textbooks-reger-max-modulation-61",
    "textbooks-reger-max-modulation-81",
    "textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-24a",
    "textbooks-tchaikovsky-piotr-ilyich-guide-to-the-practical-study-of-harmony-173c",
];

/// The most ways on one side of a moment, and the most readings of the piece, that are listed for a reading offered. One with
/// more is not compared.
const MOST_WAYS: usize = 2000;
const MOST_PATHS: usize = 20_000;

/// How far the verdicts look from the moment here, in quarter notes: less than the bench's, so that more of the ways can
/// be listed.
const REACH: f64 = 2.0;

/// The runs on one side of a hypothesis, nearest first, its own the first: each with its label's place in the list of
/// labels, and the frame of its far side.
type Way = Vec<(usize, usize)>;

struct Lister<'a> {
    heard: Heard<'a>,
    futures: &'a Futures,
    first_frames: &'a [usize],
    /// The frames beyond which runs are left out, but for the first.
    reach: (usize, usize),
    labels: Vec<Label>,
    found: HashMap<(KeyHypothesisId, bool), Option<BTreeSet<Way>>>,
}

impl Lister<'_> {
    fn label(&mut self, hypothesis: KeyHypothesisId) -> usize {
        let label = self.heard.segment(hypothesis).label();
        self.labels.iter().position(|other| *other == label).unwrap_or_else(|| {
            self.labels.push(label);
            self.labels.len() - 1
        })
    }

    /// Returns every way on after the hypothesis, or the one before it, or `None` where there are too many.
    fn ways(&mut self, hypothesis: KeyHypothesisId, is_after: bool) -> Option<BTreeSet<Way>> {
        if let Some(found) = self.found.get(&(hypothesis, is_after)) {
            return found.clone();
        }
        let heard = self.heard;
        let slice = heard.slice_of(hypothesis);
        let near = self.first_frames[if is_after { slice + 1 } else { slice }];
        let own = self.label(hypothesis);
        let next: Vec<KeyHypothesisId> = if is_after {
            self.futures.next_of(hypothesis).map(|(next, _)| next).collect()
        } else {
            let parent = heard.parent_of(hypothesis);
            let own = (parent != KeyHypothesisId::NONE).then_some(parent);
            own.into_iter().chain(heard.merged().pasts_of(hypothesis)).collect()
        };
        // Whether the chord goes on: the segment is extended, or the one before is a past with the same chord.
        let goes_on = |before: KeyHypothesisId, after: KeyHypothesisId| match heard.parent_of(after) == before
        {
            true => heard.previous_of(after) != before,
            false => heard.segment(before).heard.chord == heard.segment(after).heard.chord,
        };
        let mut ways = BTreeSet::new();
        let mut is_listed = true;
        for other in next.iter().copied() {
            let goes_on = if is_after { goes_on(hypothesis, other) } else { goes_on(other, hypothesis) };
            let Some(others) = self.ways(other, is_after) else {
                is_listed = false;
                break;
            };
            for mut way in others {
                if !goes_on {
                    way.insert(0, (own, near));
                } else if !is_after {
                    way[0].0 = own;
                }
                let is_far = |far: usize| if is_after { far > self.reach.1 } else { far < self.reach.0 };
                let kept = (1..way.len()).find(|&i| is_far(way[i - 1].1)).unwrap_or(way.len());
                way.truncate(kept.max(2));
                ways.insert(way);
            }
            if ways.len() > MOST_WAYS {
                is_listed = false;
                break;
            }
        }
        if next.is_empty() {
            let start = self.first_frames[heard.segment(hypothesis).heard.start as usize];
            ways.insert(vec![(own, if is_after { near } else { start })]);
        }
        let found = is_listed.then_some(ways);
        self.found.insert((hypothesis, is_after), found.clone());
        found
    }

    /// Returns every reading of the piece that gives the moment `label` from one of the givers.
    fn paths(&mut self, givers: &[KeyHypothesisId], label: Label) -> Option<Vec<Path>> {
        let mut paths = Vec::new();
        for &giver in givers {
            let (before, after) = (self.ways(giver, false)?, self.ways(giver, true)?);
            let is_named = after.iter().any(|way| self.labels[way[0].0] == label);
            if paths.len() + before.len() * after.len() > MOST_PATHS {
                return None;
            }
            for after in after.iter().filter(|way| !is_named || self.labels[way[0].0] == label) {
                for before in &before {
                    let mut runs: Vec<(usize, usize, Label)> = Vec::new();
                    let ends = before.windows(2).map(|pair| (pair[1].1, pair[0].1, self.labels[pair[1].0]));
                    runs.extend(ends);
                    runs.reverse();
                    runs.push((before[0].1, after[0].1, label));
                    runs.extend(after.windows(2).map(|pair| (pair[0].1, pair[1].1, self.labels[pair[1].0])));
                    runs.retain(|(start, end, _)| start < end);
                    paths.push(Path::of(runs));
                }
            }
        }
        Some(paths)
    }
}

/// Returns how many readings offered were compared, how many could not be, and those whose verdicts differ.
fn compare(
    piece: &BenchPiece,
    rules: &RuleSet,
    config: &EvalConfig,
    point: JudgingPoint,
) -> (usize, usize, Vec<String>) {
    let config = point.config(config);
    let slices = &piece.slices;
    let analysis = analyze(slices, rules, &config.offers.engine);
    let count = piece.analyses[0].1.len();
    let first_frames = first_frames(slices, count);
    let reach = config.judging().pivot_frames;
    let (mut few, mut every, mut unlisted) = (Vec::new(), Vec::new(), 0);
    let mut kept = Kept::default();
    for at in 0..slices.len() {
        let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
        let given = offered_given_at(&analysis, slices, at, &config.offers);
        let Some(pool) = OfferPool::for_offers(&heard, &config.offers) else {
            few.push(vec![]);
            every.push(vec![]);
            continue;
        };
        let mut paths = HeldPaths::new(heard, Some(&pool), &first_frames, (piece, &config, &mut kept));
        let mut lister = Lister {
            heard,
            futures: pool.futures().expect("futures"),
            first_frames: &first_frames,
            reach: (first_frames[at].saturating_sub(reach + 1), first_frames[at + 1] + reach + 1),
            labels: Vec::new(),
            found: HashMap::new(),
        };
        let (mut few_here, mut every_here) = (Vec::new(), Vec::new());
        for (given, _) in given {
            let (givers, label) = (given.givers(), given.label());
            let Some(all) = lister.paths(&givers, label) else {
                unlisted += 1;
                continue;
            };
            few_here.push(paths.offer(&givers, label));
            every_here.push(Offer { label, paths: all.into() });
        }
        few.push(few_here);
        every.push(every_here);
    }
    let compared = few.iter().map(Vec::len).sum();
    let experts = PieceExperts::new(piece, &config);
    let verdicts = |offers: &[Vec<Offer>]| -> Vec<Vec<OfferedVerdict>> {
        experts.offered_verdicts(&slice_values_by_frame(slices, count, offers))
    };
    let offered = slice_values_by_frame(slices, count, &few);
    let mut differences = Vec::new();
    for (frame, (few, every)) in verdicts(&few).iter().zip(verdicts(&every)).enumerate() {
        for (index, (few, every)) in few.iter().zip(&every).enumerate() {
            // Which reason is named for a reading that is unexplained in its key and its chord may differ.
            let categories = |verdict: &OfferedVerdict| (verdict.kind.category(), verdict.key, verdict.chord);
            if categories(few) != categories(every) {
                let label = offered[frame][index].label;
                differences
                    .push(format!("{} {point:?} {frame} {label:?}: {few:?} against {every:?}", piece.id));
            }
        }
    }
    (compared, unlisted, differences)
}

#[test]
fn a_reading_offered_is_judged_as_within_every_reading_of_the_piece_it_is_offered_from() {
    if !is_evidence_run("a_reading_offered_is_judged_as_within_every_reading_of_the_piece") {
        return;
    }
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the ways of the readings offered not checked");
        return;
    };
    let named = std::env::var("HARMO_WAYS_PIECES").ok();
    let ids: Vec<&str> = named.as_deref().map_or(PIECES.to_vec(), |named| named.split(',').collect());
    let entries: Vec<_> = manifest.pieces.iter().filter(|p| ids.contains(&p.id.as_str())).collect();
    let (pieces, errors) = load_pieces(&manifest, &entries);
    assert!(errors.is_empty(), "pieces failed to load: {errors:?}");
    let (rules, offers) = listener_setup();
    let config = EvalConfig { offers, pivot_limit: REACH, ..EvalConfig::default() };
    let places: Vec<_> = pieces.iter().flat_map(|p| JudgingPoint::ALL.map(|point| (p, point))).collect();
    let found: Vec<_> =
        places.par_iter().map(|(piece, point)| compare(piece, &rules, &config, *point)).collect();
    let (compared, unlisted) = found.iter().fold((0, 0), |sum, f| (sum.0 + f.0, sum.1 + f.1));
    eprintln!("{compared} readings offered compared, {unlisted} with too many ways to list");
    let differences: Vec<&String> = found.iter().flat_map(|f| &f.2).collect();
    assert!(
        differences.is_empty(),
        "{} verdicts differ, the first:\n{}",
        differences.len(),
        differences.iter().take(12).map(|d| d.as_str()).collect::<Vec<_>>().join("\n")
    );
    assert!(compared > 200, "only {compared} readings offered compared");
}
