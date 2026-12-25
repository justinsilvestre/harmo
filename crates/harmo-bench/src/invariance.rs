//! Checks that need no expert: a piece is changed in a way that should leave what a listener hears the same, and the
//! readings offered at each moment are compared with those of the piece as written.
//! - **Another key:** a listener without absolute pitch hears a transposed piece alike.
//! - **Cut off halfway:** what is heard at a moment cannot depend on music that has not sounded. The moments compared
//!   are those whose readings can be given by the cut (`Heard::given_at`), as in `tests/prefix_invariance.rs`.
//! - **Note lengths halved:** the same music may be written in quarters or in eighths, at a tempo that makes them sound
//!   the same. The metre is halved with the notes, and the listener's delays are halved too, so that both versions are
//!   heard for as long after each moment.
//!
//! `tests/invariance.rs` requires the first two to hold; `harmo invariance` measures all three.

mod changed;

pub use changed::{halved, transposed, transposition_towards_c};

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::pitch::Tpc;
use harmo::score::model::{Offset, Score};
use harmo::score::slicing::slice_score;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::Serialize;

/// A change that should leave what a listener hears the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Change {
    Transposed,
    CutHalfway,
    Halved,
}

/// Every change, in the order in which they are reported.
pub const CHANGES: [Change; 3] = [Change::Transposed, Change::CutHalfway, Change::Halved];

impl Change {
    /// The change's name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Change::Transposed => "transpose",
            Change::CutHalfway => "cut",
            Change::Halved => "halve",
        }
    }
}

/// The readings offered for a stretch of the music in which nothing changes.
#[derive(Clone, Debug, PartialEq)]
pub struct OfferedMoment {
    pub start: Offset,
    pub duration: Offset,
    /// When the readings can be given: once the music that the rules listened to has been heard.
    pub given_at: Offset,
    pub offered: Vec<Label>,
}

/// How the readings offered for a piece changed. Times are in quarter notes of the piece as written.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Comparison {
    /// How much of the music was compared.
    pub compared: Offset,
    /// How much of it is offered other readings.
    pub differs: Offset,
    /// How much of it is offered the same readings in another order.
    pub reordered: Offset,
    /// The readings offered for the piece as written alone, and for the changed piece alone, each weighted by how long
    /// its moment lasts.
    pub lost: f64,
    pub gained: f64,
    /// The first moment offered other readings.
    pub first_difference: Option<Difference>,
}

/// A moment offered other readings once the piece is changed.
#[derive(Clone, Debug, Serialize)]
pub struct Difference {
    pub start: Offset,
    /// The readings offered for the piece as written alone, and for the changed piece alone, named in the key of the
    /// piece as written.
    pub lost: Vec<String>,
    pub gained: Vec<String>,
}

/// Compares the readings offered for a score with those offered for it changed.
pub fn compare(score: &Score, change: Change, (rules, config): (&RuleSet, &OfferConfig)) -> Comparison {
    let written = offered_moments(score, rules, config);
    compared_with(&written, score, change, (rules, config))
}

/// Compares the readings offered for a score, `written`, with those offered for it changed.
pub fn compared_with(
    written: &[OfferedMoment],
    score: &Score,
    change: Change,
    (rules, config): (&RuleSet, &OfferConfig),
) -> Comparison {
    match change {
        Change::Transposed => {
            let fifths = transposition_towards_c(score);
            let changed = offered_moments(&transposed(score, fifths), rules, config);
            comparison(written, &back_from(&changed, 1.0, fifths))
        }
        Change::CutHalfway => {
            let cut = score.first_bars(score.measures.len() / 2);
            let known = cut.end() + 1e-6;
            let changed = offered_moments(&cut, rules, config);
            let comparable = written.iter().take_while(|m| m.given_at <= known).count().min(changed.len());
            comparison(&written[..comparable], &changed[..comparable])
        }
        Change::Halved => {
            let changed = offered_moments(&halved(score), rules, &halved_delays(config));
            comparison(written, &back_from(&changed, 2.0, 0))
        }
    }
}

/// The settings with each delay half as long, for a score whose notes are half as long.
pub fn halved_delays(config: &OfferConfig) -> OfferConfig {
    OfferConfig { offer_lag: config.offer_lag / 2.0, settled_lag: config.settled_lag / 2.0, ..config.clone() }
}

/// Returns the readings offered for each slice of a score, from the states held `offer_lag` after it begins.
pub fn offered_moments(score: &Score, rules: &RuleSet, config: &OfferConfig) -> Vec<OfferedMoment> {
    let slices = slice_score(score);
    let analysis = analyze(&slices, rules, &config.engine);
    let moment = |at: usize| OfferedMoment {
        start: slices[at].start,
        duration: slices[at].duration,
        given_at: Heard::at(&analysis, &slices, at, config.offer_lag).given_at(),
        offered: offered_at(&analysis, &slices, at, config),
    };
    (0..slices.len()).map(moment).collect()
}

/// Returns the moments of a changed score as they lie in the score as written, `stretch` times as long and `fifths` lower
/// on the line of fifths.
fn back_from(moments: &[OfferedMoment], stretch: f64, fifths: Tpc) -> Vec<OfferedMoment> {
    let back = |m: &OfferedMoment| OfferedMoment {
        start: m.start * stretch,
        duration: m.duration * stretch,
        given_at: m.given_at * stretch,
        offered: m.offered.iter().map(|label| moved(label, -fifths)).collect(),
    };
    moments.iter().map(back).collect()
}

/// Returns a label `fifths` higher on the line of fifths.
fn moved(label: &Label, fifths: Tpc) -> Label {
    let key = |key: Key| Key { tonic: key.tonic + fifths, ..key };
    Label { key: key(label.key), tonicized: label.tonicized.map(key), root: label.root + fifths, ..*label }
}

/// Compares two lists of moments that cut the music at the same places.
fn comparison(written: &[OfferedMoment], changed: &[OfferedMoment]) -> Comparison {
    assert_eq!(written.len(), changed.len(), "the change keeps the slices of the score");
    let mut found = Comparison::default();
    for (a, b) in written.iter().zip(changed) {
        assert!((a.start - b.start).abs() < 1e-3, "the slices begin together: {} and {}", a.start, b.start);
        let (lost, gained) = (missing(&a.offered, &b.offered), missing(&b.offered, &a.offered));
        found.compared += a.duration;
        found.lost += a.duration * lost.len() as f64;
        found.gained += a.duration * gained.len() as f64;
        if !lost.is_empty() || !gained.is_empty() {
            found.differs += a.duration;
            found.first_difference.get_or_insert(Difference { start: a.start, lost, gained });
        } else if a.offered != b.offered {
            found.reordered += a.duration;
        }
    }
    found
}

/// The names of the readings of `from` that `other` lacks.
fn missing(from: &[Label], other: &[Label]) -> Vec<String> {
    let name = |label: &Label| format!("{} in {}", label.figure(), label.key.name());
    from.iter().filter(|label| !other.contains(label)).map(name).collect()
}
