//! Readings offered beyond the offer margin, from round 38: where nothing else is offered within the margin
//! beside the first reading, the best-scoring reading of its chord in a key that one of the two readings tonicizes
//! where the other modulates to it is offered after it, whatever its score gap. Among the readings the search holds, the gap to the first barely tells acceptable
//! alternatives from unexplained ones, and for these readings not at all: they are acceptable about as often far
//! below the first as close to it (round 38).
//! Only what is offered changes: the search, the reading ranked first at the end and the reading at the time stay the same.

use crate::engine::model::KeyHypothesisId;
use crate::engine::path::SegmentReading;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::label_relation::label_relation;
use crate::offers::offer::pool::OfferPool;
use crate::score::model::Offset;
use crate::theory::label::Label;
use std::cell::LazyCell;

/// Whether readings in a related key are offered beyond the offer margin.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelatedKeyOffers {
    Off,
    /// The first reading's chord, with its inversion, in a key that one of the two readings tonicizes where the
    /// other modulates to it. Kostka, Payne and Almén (2023, p. 298) hold that the line between tonicization and
    /// modulation "is not clearly defined".
    Tonicization,
}

impl RelatedKeyOffers {
    /// Reports whether an alternative with the given label may be offered beyond the offer margin beside the
    /// first reading's label.
    pub fn admits(self, alternative: &Label, first: &Label) -> bool {
        let (differs_in, relation) = label_relation(alternative, first);
        self == RelatedKeyOffers::Tonicization
            && differs_in == "key"
            && relation == "tonicization against modulation"
    }
}

/// How near the moment, in quarter notes, the first reading's interpretation must hear the other key for a
/// reading of its chord in that key to be offered: the window within which the verdicts also count a change
/// of key placed at another chord as the same change. Round 55 measured wider windows (12 / 16 / 24 / 32 / 64
/// against 8: both experts' keys offered on tune +0.49 / +0.61 / +0.80 / +0.67 / +0.87 against +0.42), but the
/// readings they add beyond those of 8 have the expert's key right or written differently no more often than
/// unexplained, where those of 8 have it seven times as often.
pub const PIVOT_WINDOW: f64 = 8.0;

/// Where the first reading's interpretation must hold another key for a reading of the first reading's chord in that
/// key to be offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyHeld {
    /// Within the window before the moment or in the music heard since: the key left before the moment, or a key the
    /// music has since moved into.
    Near,
    /// In the music heard since the moment only: a key the music has since moved into.
    Since,
}

/// Reports whether an alternative reads the first reading's chord in another key that the first reading's own
/// interpretation holds within the window around the moment, as `held` asks, up to the point at which the offer is
/// reported. A key the listener has since heard the music move into is heard as reached through this chord, and a
/// key left just before the moment as still holding it. The two then hear one change of key placed at different
/// chords, as a chord common to two keys can be heard in either (Kostka, Payne and Almén 2023, pp. 302–303).
/// `near_segments` are the first reading's segments that end within the window before the moment or later.
pub fn places_change_elsewhere(
    (near_segments, moment): (&[SegmentReading], Offset),
    first: &Label,
    alternative: &Label,
    held: KeyHeld,
) -> bool {
    let (differs_in, _) = label_relation(alternative, first);
    if differs_in != "key" || alternative.key == first.key {
        return false;
    }
    near_segments.iter().any(|s| s.label.key == alternative.key && is_held(s.start..s.end, moment, held))
}

/// Reports whether a segment spanning `span` holds its key as `held` asks: it lies within `PIVOT_WINDOW` of the
/// moment, and, for `KeyHeld::Since`, begins after it.
pub fn is_held(span: std::ops::Range<f64>, moment: f64, held: KeyHeld) -> bool {
    let is_near = span.end > moment - PIVOT_WINDOW && span.start < moment + PIVOT_WINDOW;
    is_near && (held == KeyHeld::Near || span.start > moment + 1e-6)
}

/// Returns, where no reading but the first is offered within the offer margin, the best-scoring reading of the
/// first reading's chord in a related key that `related_key_offers` admits, whatever its score gap; or, with
/// `pivot`, in another key that the first reading's interpretation holds near the moment (`places_change_elsewhere`):
/// beside other readings, before the moment or in the music heard since; beside the first alone, only a key the
/// music has moved into since the moment, since a key it has left was mostly judged wrong there.
pub fn related_key_reading(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
    offered: &[(KeyHypothesisId, Label)],
    pivot: bool,
) -> Option<(KeyHypothesisId, Label)> {
    let (first_holder, first) = match offered {
        [only] => only,
        [first, ..] if pivot => first,
        _ => return None,
    };
    if config.offer_count < 2 || config.related_key_offers == RelatedKeyOffers::Off {
        return None;
    }
    let reading =
        |hypothesis: KeyHypothesisId| Some((hypothesis, heard.reading_at(hypothesis, heard.now())?));
    let is_beyond = |n: KeyHypothesisId| pool.best - pool.score(heard, n) > config.offer_margin;
    let beyond = pool.hypotheses.iter().filter(|&&n| is_beyond(n) && !pool.is_merged(n));
    let moment = heard.slices()[heard.now()].start;
    let near_segments = LazyCell::new(|| heard.segments_ending_after(*first_holder, moment - PIVOT_WINDOW));
    let admits = |(_, label): &(KeyHypothesisId, Label)| {
        if pivot {
            let held = if offered.len() == 1 { KeyHeld::Since } else { KeyHeld::Near };
            places_change_elsewhere((&near_segments, moment), first, label, held)
        } else {
            config.related_key_offers.admits(label, first)
        }
    };
    beyond.filter_map(|&n| reading(n)).find(admits)
}
