//! The experts' labels of a score, where it is a piece of the corpus.

use crate::args::Args;
use crate::view::expert::piece_of_score;
use harmo::score::model::Score;
use harmo::theory::label::Label;
use harmo_bench::groundtruth::{TimedLabel, load_labels};
use harmo_bench::manifest::Manifest;
use std::path::Path;

/// Each expert's labels in time order. None for a score that is no piece of the corpus.
#[derive(Default)]
pub struct ExpertReadings {
    analyses: Vec<Vec<TimedLabel>>,
}

impl ExpertReadings {
    /// Finds the experts of the score at `path` in the corpus that `--data` names.
    pub fn of_score(args: &Args, path: &Path, score: &Score) -> ExpertReadings {
        let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")));
        let Ok(manifest) = manifest else { return ExpertReadings::default() };
        let Some(piece) = piece_of_score(&manifest, path) else { return ExpertReadings::default() };
        let labels =
            piece.analyses.values().filter_map(|file| load_labels(&manifest.root.join(file), score).ok());
        ExpertReadings { analyses: labels.collect() }
    }

    /// Each reading that some expert gives a time, once.
    pub fn at(&self, time: f64) -> Vec<Label> {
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
