//! Judges the readings of a piece frame by frame and counts their practical verdicts.

use crate::equivalence::detail::JudgedReading;
use crate::equivalence::{Credit, ExpertView, Judging};
use crate::practical::chord::ChordPlace;
use crate::practical::counts::{DELAYS, FrameKinds, PracticalCounts};
use crate::practical::key::{Judged, KeyVerdict, key_category, key_relation};
use crate::practical::{Category, ExpertRuns, Kind, ReadingRuns, Refinements, credited_kind, kind_against};
use crate::runner::{BenchPiece, EvalConfig, now_frames};
use harmo::engine::search::Analysis;
use harmo::offers::config::OfferConfig;
use harmo::score::frames::LabelRuns;
use harmo::theory::label::Label;

/// The experts of a piece, the main one first, ready to judge readings against.
pub struct PieceExperts<'a> {
    piece: &'a BenchPiece,
    views: Vec<ExpertView<'a>>,
    runs: Vec<LabelRuns>,
    refinements: Refinements,
}

impl<'a> PieceExperts<'a> {
    pub fn new(piece: &'a BenchPiece, config: &EvalConfig) -> PieceExperts<'a> {
        let indices = 0..piece.analyses.len();
        PieceExperts {
            piece,
            views: indices.map(|index| piece.expert_view(index, practical_judging(config))).collect(),
            runs: piece.analyses.iter().map(|(_, labels)| LabelRuns::new(labels)).collect(),
            refinements: Refinements::ADOPTED,
        }
    }

    /// Returns the same experts judging by other refinements of the rules.
    pub fn with(self, refinements: Refinements) -> PieceExperts<'a> {
        PieceExperts { refinements, ..self }
    }

    /// Returns the verdicts on the reading at each frame, or `None` where the main expert gives no label.
    pub fn kinds_of(&self, labels: &[Option<Label>]) -> Vec<Option<FrameKinds>> {
        let (reading, runs) = (JudgedReading::new(labels), LabelRuns::new(labels));
        let judged = ReadingRuns { reading: &reading, runs: &runs };
        (0..labels.len()).map(|frame| self.kinds_at(&judged, frame)).collect()
    }

    fn kinds_at(&self, judged: &ReadingRuns, frame: usize) -> Option<FrameKinds> {
        let against = |index: usize| self.kind_against(index, judged, frame);
        let main = against(0)?;
        let others = (1..self.views.len()).filter_map(against).map(Kind::from_another_expert);
        let any = others.fold(main, |best, kind| if kind.category() < best.category() { kind } else { best });
        Some(FrameKinds { main, any })
    }

    /// Returns the verdict on the reading at each frame against one expert alone, given by its index among the
    /// piece's analyses, or `None` where that expert gives no label.
    pub fn kinds_against(&self, index: usize, labels: &[Option<Label>]) -> Vec<Option<Kind>> {
        let (reading, runs) = (JudgedReading::new(labels), LabelRuns::new(labels));
        let judged = ReadingRuns { reading: &reading, runs: &runs };
        (0..labels.len()).map(|frame| self.kind_against(index, &judged, frame)).collect()
    }

    fn kind_against(&self, index: usize, judged: &ReadingRuns, frame: usize) -> Option<Kind> {
        let fit_at_frame = self.refinements.fit_at_frame;
        let place =
            ChordPlace { sounds: &self.piece.sounds, frame, fit_at_frame, thin: self.piece.thin[frame] };
        let expert = ExpertRuns { view: &self.views[index], runs: &self.runs[index] };
        kind_against(&expert, judged, &place, self.refinements)
    }

    /// Returns the equivalence by which the reading at each frame is written differently from one expert's label,
    /// or `None` where none makes it so.
    pub fn credits_against(&self, index: usize, labels: &[Option<Label>]) -> Vec<Option<Credit>> {
        let reading = JudgedReading::new(labels);
        let credit =
            |frame: usize| self.views[index].credit_in(&reading, frame).filter(|c| *c != Credit::Exact);
        (0..labels.len()).map(credit).collect()
    }

    /// Returns the verdict on each reading offered at each frame, the first reading first,
    /// or nothing where the main expert gives no label.
    ///
    /// The readings of one rank are judged together as a reading of the piece, so that the rules
    /// that look at a label's neighbours see the labels offered beside it at the same rank.
    /// A label also counts as right or written differently wherever it is credited on its own.
    pub fn offered_kinds(&self, offered: &[Vec<Label>]) -> Vec<Vec<Kind>> {
        let ranks = offered.iter().map(Vec::len).max().unwrap_or(0);
        let mut kinds: Vec<Vec<Kind>> = vec![Vec::new(); offered.len()];
        for rank in 0..ranks {
            let labels: Vec<Option<Label>> = offered.iter().map(|at| at.get(rank).copied()).collect();
            let judged = self.kinds_of(&labels);
            for (frame, label) in labels.iter().enumerate() {
                if let (Some(label), Some(in_reading)) = (label, judged[frame]) {
                    kinds[frame].push(self.better(in_reading.any, label, frame));
                }
            }
        }
        kinds
    }

    /// Returns the relation on the whole label that credits the reading at each frame, against any expert, the best
    /// by its nature, or `None` where none does. A label credited on its own counts, as in `offered_kinds`.
    pub fn credits_of(&self, labels: &[Option<Label>]) -> Vec<Option<Credit>> {
        let reading = JudgedReading::new(labels);
        let credit = |(frame, label): (usize, &Option<Label>)| {
            let label = label.as_ref()?;
            let in_reading = self.views.iter().filter_map(|view| view.credit_in(&reading, frame));
            let alone = self.views.iter().filter_map(|view| view.credit(label, frame));
            in_reading
                .chain(alone)
                .filter(|credit| *credit != Credit::Exact)
                .min_by_key(|credit| credit.nature())
        };
        labels.iter().enumerate().map(credit).collect()
    }

    /// Returns the equivalence that credits each reading offered at each frame, the first reading first,
    /// judged as `offered_kinds` judges it, or `None` for a reading that no equivalence credits.
    pub fn offered_credits(&self, offered: &[Vec<Label>]) -> Vec<Vec<Option<Credit>>> {
        let ranks = offered.iter().map(Vec::len).max().unwrap_or(0);
        let mut credits: Vec<Vec<Option<Credit>>> = vec![Vec::new(); offered.len()];
        for rank in 0..ranks {
            let labels: Vec<Option<Label>> = offered.iter().map(|at| at.get(rank).copied()).collect();
            for (frame, credit) in self.credits_of(&labels).into_iter().enumerate() {
                if labels[frame].is_some() {
                    credits[frame].push(credit);
                }
            }
        }
        credits
    }

    /// Returns the verdict of a label that is credited on its own at the frame, where that is better.
    fn better(&self, kind: Kind, label: &Label, frame: usize) -> Kind {
        let credits = self.views.iter().filter_map(|view| view.credit(label, frame));
        let alone = credits.map(credited_kind);
        alone.chain([kind]).min_by_key(|kind| kind.category()).unwrap_or(kind)
    }

    /// Returns the category of the key alone of the reading at each frame, judged at each frame as `judged` says,
    /// the best against any expert, or `None` where the main expert gives no label.
    pub fn key_categories_of(
        &self,
        labels: &[Option<Label>],
        judged: &dyn Fn(usize) -> Judged,
    ) -> Vec<Option<Category>> {
        let reading = JudgedReading::new(labels);
        let related = self.refinements.related_keys;
        let at = |frame: usize| {
            let judging = (related, judged(frame));
            key_category(&self.views[0], &reading, frame, judging)?;
            self.views.iter().filter_map(|view| key_category(view, &reading, frame, judging)).min()
        };
        (0..labels.len()).map(at).collect()
    }

    /// Returns how the key of the reading at each frame stands against the experts' keys: the relation that its
    /// verdict on the key alone, judged at each frame as `judged` says, rests on, the best against any expert, or
    /// `None` where the main expert or the reading gives no label.
    pub fn key_relations_of(
        &self,
        labels: &[Option<Label>],
        judged: &dyn Fn(usize) -> Judged,
    ) -> Vec<Option<KeyVerdict>> {
        let reading = JudgedReading::new(labels);
        let related = self.refinements.related_keys;
        let at = |frame: usize| {
            self.views[0].labels.get(frame).copied().flatten()?;
            let label = labels[frame]?;
            let against = |view: &ExpertView| {
                let truth = view.labels.get(frame).copied().flatten()?;
                let is_same = truth.key == label.key;
                Some(if is_same {
                    KeyVerdict::Same
                } else {
                    key_relation(view, &reading, frame, (related, judged(frame)))
                })
            };
            self.views.iter().filter_map(against).min_by_key(|relation| *relation as u8)
        };
        (0..labels.len()).map(at).collect()
    }

    /// Reports whether the main expert gives a label at the frame.
    pub fn is_labelled(&self, frame: usize) -> bool {
        self.views[0].labels.get(frame).is_some_and(Option::is_some)
    }

    /// Reports whether one of the labels is an expert's label at the frame, or an equivalent of it.
    pub fn is_offered(&self, offered: &[Label], frame: usize) -> bool {
        self.views.iter().any(|view| offered.iter().any(|label| view.credit(label, frame).is_some()))
    }
}

/// Returns how the practical verdicts judge a label: with the equivalences as configured, except that the inversion
/// equivalence credits a label only where the bass it names is the lowest note sounding at the moment.
fn practical_judging(config: &EvalConfig) -> Judging {
    Judging { inversion_heard: true, ..config.judging() }
}

/// Counts the practical verdicts on the reading ranked first at the end and on the reading ranked first at the
/// time at each of `DELAYS`,
/// and on the second expert's labels where the piece has them.
pub fn practical_counts(
    analysis: &Analysis,
    piece: &BenchPiece,
    (top, offered): (&[Option<Label>], &[Vec<Label>]),
    config: &EvalConfig,
) -> PracticalCounts {
    let experts = PieceExperts::new(piece, config);
    let mut counts = PracticalCounts::default();
    let credits = experts.credits_of(top);
    for (frame, kinds) in experts.kinds_of(top).into_iter().enumerate() {
        if let Some(kinds) = kinds {
            counts.add_final(kinds, experts.is_offered(&offered[frame], frame));
            if let Some(credit) = credits[frame].filter(|_| kinds.any.is_credited()) {
                counts.add_credited(credit.name());
            }
        }
    }
    experts
        .key_categories_of(top, &|_| Judged::Alone)
        .into_iter()
        .flatten()
        .for_each(|category| counts.add_key(category));
    for (frame, kinds) in experts.offered_kinds(offered).iter().enumerate() {
        if experts.is_labelled(frame) {
            counts.add_offered(kinds);
        }
    }
    for (index, delay) in DELAYS.into_iter().enumerate() {
        let delayed = EvalConfig {
            offers: OfferConfig { offer_lag: delay, ..config.offers.clone() },
            ..config.clone()
        };
        let now = now_frames(analysis, piece, top.len(), &delayed);
        for kinds in experts.kinds_of(&now).into_iter().flatten() {
            counts.add_at_time(index, kinds);
        }
    }
    if let Some((_, second)) = piece.analyses.get(1) {
        let both = |(frame, kinds): (usize, Option<FrameKinds>)| kinds.filter(|_| second[frame].is_some());
        experts.kinds_of(second).into_iter().enumerate().filter_map(both).for_each(|k| counts.add_peer(k));
    }
    counts
}

mod layers;
pub use layers::OfferedVerdict;
