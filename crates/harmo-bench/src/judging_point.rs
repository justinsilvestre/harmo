//! When the readings offered at each moment are judged (docs/measures.md, "Two judging points").

use super::runner::EvalConfig;
use harmo::offers::config::OfferConfig;
use serde::{Deserialize, Serialize};

/// A point in the music from which the readings offered at a moment are judged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JudgingPoint {
    /// Once the whole piece has been heard. The figures that decide whether a change is kept are judged here.
    #[default]
    End,
    /// `OfferConfig::settled_lag` quarter notes after the moment, two bars of 4/4 by default: a second check, which
    /// shows how the engine does while it listens.
    TwoBars,
}

impl JudgingPoint {
    pub const ALL: [JudgingPoint; 2] = [JudgingPoint::End, JudgingPoint::TwoBars];

    /// Returns how many quarter notes after each moment the readings offered are judged.
    pub fn lag(self, offers: &OfferConfig) -> f64 {
        match self {
            JudgingPoint::End => f64::INFINITY,
            JudgingPoint::TwoBars => offers.settled_lag,
        }
    }

    /// Returns the configuration that offers the readings of each moment as they stand at this point.
    pub fn config(self, config: &EvalConfig) -> EvalConfig {
        let offers = OfferConfig { offer_lag: self.lag(&config.offers), ..config.offers.clone() };
        EvalConfig { offers, ..config.clone() }
    }

    /// The name of the point's field in `ByPoint`, under which runs save its figures.
    pub fn key(self) -> &'static str {
        match self {
            JudgingPoint::End => "at_end",
            JudgingPoint::TwoBars => "two_bars",
        }
    }

    /// Names the point without the delay that a run was made with.
    pub fn name(self) -> &'static str {
        match self {
            JudgingPoint::End => "at the end of the piece",
            JudgingPoint::TwoBars => "two bars after each moment",
        }
    }

    /// Says when the point is, after "judged" or "offered": `settled_lag` is the setting of that name.
    pub fn text(self, settled_lag: f64) -> String {
        match self {
            JudgingPoint::End => self.name().to_string(),
            JudgingPoint::TwoBars => format!("{settled_lag} quarter notes after each moment"),
        }
    }
}

/// A value for each judging point.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ByPoint<T> {
    #[serde(default)]
    pub at_end: T,
    #[serde(default)]
    pub two_bars: T,
}

impl<T> ByPoint<T> {
    pub fn from_fn(mut value: impl FnMut(JudgingPoint) -> T) -> ByPoint<T> {
        ByPoint { at_end: value(JudgingPoint::End), two_bars: value(JudgingPoint::TwoBars) }
    }

    pub fn at(&self, point: JudgingPoint) -> &T {
        match point {
            JudgingPoint::End => &self.at_end,
            JudgingPoint::TwoBars => &self.two_bars,
        }
    }

    pub fn at_mut(&mut self, point: JudgingPoint) -> &mut T {
        match point {
            JudgingPoint::End => &mut self.at_end,
            JudgingPoint::TwoBars => &mut self.two_bars,
        }
    }

    pub fn map<U>(self, mut change: impl FnMut(T) -> U) -> ByPoint<U> {
        ByPoint { at_end: change(self.at_end), two_bars: change(self.two_bars) }
    }
}
