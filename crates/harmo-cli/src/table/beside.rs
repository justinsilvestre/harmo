//! What is known of a score's moments from outside the engine: the experts' labels, and the verdicts of blind judges.

use crate::analyze::ScoreSearch;
use crate::args::Args;
use crate::explain::trace::label_named;
use crate::judged::judgements;
use crate::view::expert::piece_of_score;
use harmo::score::model::Score;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::label::Label;
use harmo_bench::groundtruth::{TimedLabel, load_labels};
use harmo_bench::judgements::{Judged, Subject};
use harmo_bench::manifest::Manifest;
use harmo_bench::offered::lists::parse_key;
use std::path::Path;

/// What is known of a piece of the corpus. Nothing for another score.
#[derive(Default)]
pub struct Beside {
    /// Each expert's labels in time order.
    analyses: Vec<Vec<TimedLabel>>,
    judged: Vec<Judged>,
}

/// What is known of one moment.
#[derive(Default)]
pub struct BesideMoment {
    /// Each reading that some expert gives it, once.
    pub experts: Vec<Label>,
    /// The readings, chords and keys that judges were asked about there.
    pub judged: Vec<Judged>,
}

impl Beside {
    /// Finds the experts' labels of the score at `path` in the corpus that `--data` names, and the verdicts given on its
    /// readings.
    pub fn of_score(args: &Args, path: &Path, score: &Score) -> Beside {
        let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")));
        let Ok(manifest) = manifest else { return Beside::default() };
        let Some(piece) = piece_of_score(&manifest, path) else { return Beside::default() };
        let labels =
            piece.analyses.values().filter_map(|file| load_labels(&manifest.root.join(file), score).ok());
        let judged = judgements(args).map(|judgements| judgements.of_piece(&piece.id).to_vec());
        Beside { analyses: labels.collect(), judged: judged.unwrap_or_default() }
    }

    /// What is known of the moment of a slice.
    pub fn at(&self, search: &ScoreSearch, slice: usize) -> BesideMoment {
        let span = (search.slices[slice].start, search.slices[slice].start + search.slices[slice].duration);
        let judged = self.judged.iter().filter(|judged| judged.is_within(span)).cloned().collect();
        BesideMoment { experts: self.experts_at(span.0), judged }
    }

    fn experts_at(&self, time: f64) -> Vec<Label> {
        let mut found: Vec<Label> = Vec::new();
        for labels in &self.analyses {
            let current = labels.iter().take_while(|(start, _)| *start <= time + 1e-6).last();
            if let Some(label) = current.and_then(|(_, label)| *label).filter(|label| !found.contains(label))
            {
                found.push(label);
            }
        }
        found
    }
}

impl BesideMoment {
    /// The readings that must have a row: the experts', and those judged.
    pub fn readings(&self, search: &ScoreSearch) -> Vec<Label> {
        let mut readings = self.experts.clone();
        let judged = self.judged.iter().filter(|judged| judged.subject == Subject::Reading);
        for label in judged.filter_map(|judged| reading_named(&judged.named, search)) {
            if !readings.contains(&label) {
                readings.push(label);
            }
        }
        readings
    }
}

/// Returns the reading written `KEY: FIGURE`, if the vocabulary writes one so.
pub fn reading_named(name: &str, search: &ScoreSearch) -> Option<Label> {
    let (key, figure) = name.split_once(": ")?;
    let key = parse_key(key)?;
    let tonic = Label::new(key, None, Chord::new(key.tonic, Quality::Major), key.tonic);
    label_named(figure, tonic, search)
}
