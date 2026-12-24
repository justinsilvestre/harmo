//! The verdicts that blind judges gave on readings, from the folders of the rounds that made them (`tools/practical`). A
//! folder holds the places judged, each with a name, and the judges' files, which name a place and give a verdict with its
//! reason. Nothing is copied from the folders, so a new round's verdicts are read as soon as they are saved.

mod files;
pub mod still_offered;

use crate::offered::lists::parse_key;
use harmo::pitch::tpc_name;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

/// The folder of the rounds, from the root of the repository.
pub const ROUNDS: &str = "tools/practical";

/// What a judge was asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    /// A whole reading, "A: ii7".
    Reading,
    /// A chord in no key, "B mm7 7".
    Chord,
    Key,
}

/// One judge's verdict.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Judgement {
    /// In the words of the judge's round, such as "wrong", "doubtful" or "plausible".
    pub verdict: String,
    pub reason: String,
    /// The judge's file, from the folder of the rounds.
    pub by: String,
}

/// A reading, chord or key of one moment with every verdict given on it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Judged {
    #[serde(skip)]
    pub piece: String,
    /// The moment, in quarter notes from the start of the piece.
    pub time: f64,
    pub subject: Subject,
    pub named: String,
    pub judgements: Vec<Judgement>,
}

/// How many of the judges found a reading wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Found {
    WrongByAll,
    WrongBySome,
    WrongByNone,
}

impl Judged {
    /// How many judges found it wrong.
    pub fn count_wrong(&self) -> usize {
        self.judgements.iter().filter(|judgement| judgement.verdict == "wrong").count()
    }

    pub fn found(&self) -> Found {
        match self.count_wrong() {
            0 => Found::WrongByNone,
            wrong if wrong == self.judgements.len() => Found::WrongByAll,
            _ => Found::WrongBySome,
        }
    }

    /// Whether a reading is the one judged, or has the chord or key judged.
    pub fn is_about(&self, label: &Label) -> bool {
        match self.subject {
            Subject::Reading => self.named == format!("{}: {}", label.key.name(), label.figure()),
            Subject::Chord => self.named == chord_named(label),
            Subject::Key => parse_key(&self.named) == Some(label.key),
        }
    }

    /// Whether the moment judged lies in a stretch of the music.
    pub fn is_within(&self, (start, end): (f64, f64)) -> bool {
        // The rounds wrote their times with three decimals.
        self.time >= start - 2e-3 && self.time < end - 2e-3
    }

    /// The first frame of the moment judged. A moment that begins between two frames is heard at the second.
    pub fn frame(&self) -> usize {
        (self.time / FRAME - 0.02).ceil().max(0.0) as usize
    }
}

/// Names a chord as the rounds did: its root, quality and figured bass.
fn chord_named(label: &Label) -> String {
    let has_seventh = label.chord().members().count() > 3;
    let figures = if has_seventh { ["7", "65", "43", "2"] } else { ["", "6", "64", ""] };
    let figure = figures.get(label.inversion as usize).copied().unwrap_or("");
    format!("{} {} {figure}", tpc_name(label.root), label.quality.label()).trim_end().to_string()
}

/// Every reading judged, by piece.
#[derive(Debug, Default)]
pub struct Judgements {
    by_piece: HashMap<String, Vec<Judged>>,
    /// The judges' files with a verdict on a place that no file describes.
    pub unplaced: Vec<String>,
}

impl Judgements {
    /// Reads the verdicts of every round under a folder.
    pub fn read(rounds: &Path) -> Result<Judgements, String> {
        files::read(rounds)
    }

    /// The readings judged in a piece, in time order.
    pub fn of_piece(&self, piece: &str) -> &[Judged] {
        self.by_piece.get(piece).map_or(&[], Vec::as_slice)
    }

    /// How many readings, chords and keys were judged.
    pub fn len(&self) -> usize {
        self.by_piece.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.by_piece.is_empty()
    }

    /// Adds a verdict, beside those already given on the same reading of the same moment.
    fn add(&mut self, judged: Judged) {
        let known = self.by_piece.entry(judged.piece.clone()).or_default();
        let is_same = |other: &&mut Judged| {
            (other.subject, &other.named) == (judged.subject, &judged.named)
                && (other.time - judged.time).abs() < 0.01
        };
        match known.iter_mut().find(is_same) {
            Some(same) => same.judgements.extend(judged.judgements),
            None => known.push(judged),
        }
    }
}
