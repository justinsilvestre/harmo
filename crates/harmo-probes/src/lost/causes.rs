//! Why acceptable readings offered two quarter notes after a moment are no longer offered two bars after it
//! (`probe-lost --causes`), by kind of reading: evidence heard since against them, the music after them
//! heard otherwise because the search continued only better hearings (a merge at a later chord), pruning,
//! or a full list or the offer filter.

use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::label_relation::label_relation;
use harmo::offers::offer::pool::OfferPool;
use harmo::score::frames::{FRAME, frame_slices};
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_of;
use harmo_bench::practical::tally::{OfferedVerdict, PieceExperts};
use harmo_bench::runner::{BenchPiece, EvalConfig, offered_frames, top_frames};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};

/// Why a reading offered at the first time is not offered at the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cause {
    /// Its best holder reads the later music as the reading ranked first does, chord for chord, and still
    /// falls beyond the offer margin: the rules count what was heard since against it.
    Evidence,
    /// Its best holder hears the later chords otherwise than the reading ranked first: new readings of the
    /// later music opened only after better hearings, so the hearings that kept it had to go on worse.
    Continuation,
    /// No hypothesis held at the second time reads the moment so, but a hearing merged where a new chord began
    /// since the moment does (with `--merged-margin`, see `engine::merged`): the search followed the music after
    /// it only from a better hearing, and it stands beyond the offer margin or among readings not offered.
    Merged,
    /// No hypothesis held at the second time, in the beam or beside it, reads the moment so,
    /// nor any hearing merged since that the search recorded.
    Pruned,
    /// It is held within the offer margin, but the list is full or the offer filter leaves it out.
    ListOrFilter,
}

pub const CAUSES: [Cause; 5] =
    [Cause::Evidence, Cause::Continuation, Cause::Merged, Cause::Pruned, Cause::ListOrFilter];

impl Cause {
    pub fn name(self) -> &'static str {
        match self {
            Cause::Evidence => "evidence heard since",
            Cause::Continuation => "later music heard otherwise",
            Cause::Merged => "merged at a new chord",
            Cause::Pruned => "pruned",
            Cause::ListOrFilter => "list full or filtered",
        }
    }
}

/// One acceptable reading lost at a slice, with the labelled frames it was lost at.
#[derive(Clone, Debug)]
pub struct Loss {
    pub piece: String,
    pub place: String,
    pub reading: Label,
    pub kind: String,
    pub cause: Cause,
    /// How far its best holder lies below the best at the second time, where one holds it.
    pub gap: Option<f32>,
    pub frames: u64,
}

/// The losses over every piece, and the labelled frames.
pub struct LostCauses {
    pub frames: u64,
    pub losses: Vec<Loss>,
}

/// Finds the acceptable readings lost between `EvalConfig::offer_lag` and `EvalConfig::settled_lag`.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> LostCauses {
    let found: Vec<(u64, Vec<Loss>)> =
        pieces.par_iter().map(|piece| piece_losses(piece, rules, config)).collect();
    let frames = found.iter().map(|(frames, _)| frames).sum();
    LostCauses { frames, losses: found.into_iter().flat_map(|(_, losses)| losses).collect() }
}

fn piece_losses(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> (u64, Vec<Loss>) {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let count = top_frames(&analysis, piece).len();
    let settled = config.settled();
    let early = offered_frames(&analysis, piece, count, config);
    let late = offered_frames(&analysis, piece, count, &settled);
    let experts = PieceExperts::new(piece, config);
    let verdicts = experts.offered_verdicts(&harmo_bench::offered::contexts::Offer::alone(&early));
    let slice_of = frame_slices(&piece.slices, count);
    let mut lost: HashMap<(usize, Label), Loss> = HashMap::new();
    let mut labelled = 0;
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        labelled += 1;
        let Some(first) = early[frame].first() else { continue };
        for (label, verdict) in early[frame].iter().zip(&verdicts[frame]) {
            if !is_acceptable(verdict) || late[frame].contains(label) {
                continue;
            }
            let at = slice_of[frame];
            let loss = lost.entry((at, *label)).or_insert_with(|| {
                let (cause, gap) = cause_of(&analysis, piece, (at, label), &settled);
                let (layer, relation) = label_relation(label, first);
                let kind = if label == first {
                    "the first reading".to_string()
                } else {
                    format!("{layer}: {relation}")
                };
                let place = place_of(&piece.measures, (piece.slices[at].start / FRAME).round() as usize);
                Loss {
                    piece: piece.id.clone(),
                    place: place.unwrap_or_default(),
                    reading: *label,
                    kind,
                    cause,
                    gap,
                    frames: 0,
                }
            });
            loss.frames += 1;
        }
    }
    (labelled, lost.into_values().collect())
}

/// Why `label` at slice `at` is not offered once the beam stands `config.offer_lag` later.
fn cause_of(
    analysis: &Analysis,
    piece: &BenchPiece,
    (at, label): (usize, &Label),
    config: &EvalConfig,
) -> (Cause, Option<f32>) {
    let heard = Heard::at(analysis, &piece.slices, at, config.offers.offer_lag);
    let Some(pool) = OfferPool::heard(&heard) else { return (Cause::Pruned, None) };
    let holds = |h: &&KeyHypothesisId| heard.reading_at(**h, at).as_ref() == Some(label);
    let Some(&holder) = pool.hypotheses.iter().find(holds) else { return (Cause::Pruned, None) };
    let gap = pool.best - pool.score(&heard, holder);
    if pool.is_merged(holder) {
        return (Cause::Merged, Some(gap));
    }
    if gap <= config.offers.offer_margin {
        return (Cause::ListOrFilter, Some(gap));
    }
    let first = pool.hypotheses[0];
    let cause =
        if hears_later_alike(&heard, (first, holder), at) { Cause::Evidence } else { Cause::Continuation };
    (cause, Some(gap))
}

/// Reports whether two hypotheses read every slice after both their segments covering `at` with the same chord
/// and bass, whatever the key.
fn hears_later_alike(heard: &Heard, (first, holder): (KeyHypothesisId, KeyHypothesisId), at: usize) -> bool {
    let end = |h: KeyHypothesisId| heard.segment_covering(h, at).map_or(at + 1, |s| s.slices.1);
    let after = end(first).max(end(holder));
    (after..=heard.last()).all(|slice| {
        let chord = |h: KeyHypothesisId| heard.reading_at(h, slice).map(|l| (l.root, l.quality, l.inversion));
        chord(first) == chord(holder)
    })
}

fn is_acceptable(verdict: &OfferedVerdict) -> bool {
    verdict.kind.category().is_acceptable()
}

/// Prints the share of the labelled frames lost by cause, overall and by kind, then the largest losses of
/// each cause with a command to explain them.
/// `scores` gives each piece's score path, for the commands.
pub fn print(found: &LostCauses, limit: usize, scores: &HashMap<String, String>) {
    let share = |frames: u64| 100.0 * frames as f64 / found.frames.max(1) as f64;
    let mut by_kind: BTreeMap<&str, [u64; CAUSES.len()]> = BTreeMap::new();
    let mut total = [0u64; CAUSES.len()];
    for loss in &found.losses {
        let cause = CAUSES.iter().position(|c| *c == loss.cause).expect("a cause");
        total[cause] += loss.frames;
        by_kind.entry(&loss.kind).or_default()[cause] += loss.frames;
    }
    println!(
        "acceptable readings offered at the first delay and not at the second, by cause, in % of {} labelled frames \
(a frame counts once for each reading lost there)",
        found.frames
    );
    let header: String = CAUSES.iter().map(|c| format!("{:>28}", c.name())).collect();
    println!("{:<48}{:>8}{header}", "", "all");
    let row = |name: &str, counts: &[u64; CAUSES.len()]| {
        let cells: String = counts.iter().map(|&n| format!("{:>27.2}%", share(n))).collect();
        println!("{name:<48}{:>7.2}%{cells}", share(counts.iter().sum()));
    };
    row("all", &total);
    let mut kinds: Vec<(&str, [u64; CAUSES.len()])> = by_kind.into_iter().collect();
    kinds.sort_by_key(|(_, counts)| std::cmp::Reverse(counts.iter().sum::<u64>()));
    kinds.iter().for_each(|(kind, counts)| row(kind, counts));
    for cause in CAUSES {
        let mut losses: Vec<&Loss> = found.losses.iter().filter(|loss| loss.cause == cause).collect();
        losses.sort_by_key(|loss| std::cmp::Reverse(loss.frames));
        println!("\n{}: the {} largest", cause.name(), limit.min(losses.len()));
        for loss in losses.into_iter().take(limit) {
            let gap = loss.gap.map_or(String::new(), |gap| format!(", {gap:.2} below"));
            let reading = format!("{} in {}", loss.reading.figure(), loss.reading.key.name());
            let score = scores.get(&loss.piece).map_or("SCORE", String::as_str);
            println!(
                "  {} {}  {reading} [{}]{gap}, {} frames",
                loss.piece, loss.place, loss.kind, loss.frames
            );
            println!("    harmo explain '{score}' {} --reading \"{reading}\" --path", loss.place);
        }
    }
}
