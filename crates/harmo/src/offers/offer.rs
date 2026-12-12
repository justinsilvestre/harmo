//! The offer rules: each adds to a moment's offered readings one that the beam alone would not offer.
//! Only what is offered changes: the search, the reading ranked first at the end and the reading at the time
//! stay the same.

pub mod beat_figure;
pub mod common_chord;
pub mod filter;
pub mod pool;
pub mod recalled;
pub mod related_keys;
pub mod tonic_arrival;

use crate::engine::model::KeyHypothesisId;
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::added::moment_bass::moment_bass_reading;
use crate::offers::config::OfferConfig;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};
use crate::theory::label::Label;
use beat_figure::{beat_figure_reading, struck_figure_reading};
use common_chord::common_chord_reading;
use pool::OfferPool;
use recalled::chord::recalled_chord_reading;
use recalled::key::recalled_key_reading;
use related_keys::related_key_reading;
use tonic_arrival::tonic_arrival_reading;

/// The readings offered so far for a moment, best first, each with the best hypothesis holding it.
pub type Offered = [(KeyHypothesisId, Label)];

/// Returns the reading that an offer rule adds after those offered so far, with its holder, or `None`.
pub type AddFn = fn(&Heard, &OfferPool, &OfferConfig, &Offered) -> Option<(KeyHypothesisId, Label)>;

/// An offer rule: one kind of reading added to those that the beam holds within the offer margin.
pub struct OfferRule {
    /// The rule's id, by which it is switched off as a setting with the value 0.
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// What measured the rule's worth, with the commits or samples that did.
    pub provenance: &'static str,
    pub add: AddFn,
}

/// Every offer rule, in the order in which they add their readings to the list.
pub const OFFER_RULES: &[OfferRule] = &[
    OfferRule {
        id: "offer.related_key",
        summary: "Beside a first reading offered alone, offers the best reading of its chord, whatever its score gap, \
                  in a key that one of the two readings tonicizes where the other modulates to it.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 298" }],
        provenance: "measured: the gap does not tell these readings' verdicts apart; about four in five are \
                     acceptable at any gap (round 38, 19262b2)",
        add: related_key,
    },
    OfferRule {
        id: "offer.beat_figure",
        summary: "Beside a first reading offered alone, offers its harmony as heard at the beat: with the chord member \
                  sounding lowest at the beat's onset as its bass.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 115" }],
        provenance: "adopted as a default with the chord margin at 2.0 (round 30, a0f80cb)",
        add: beat_figure,
    },
    OfferRule {
        id: "offer.key_reached_since",
        summary: "Beside a first reading offered alone, offers its chord in a key that its interpretation has moved \
                  into since the moment: one change of key placed at another chord.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 302–303" }],
        provenance: "measured: a key left before the moment was mostly judged wrong beside a lone reading (round 61)",
        add: key_reached_since,
    },
    OfferRule {
        id: "offer.common_chord_before_sign",
        summary: "In the search that holds a listener state, where the list has room, offers the first reading's \
                  chord in the key its interpretation turns to after the moment, where the moment's chord and \
                  every chord before the first chord heard in that key are diatonic in both keys: the change \
                  of key placed at a common chord before its sign.",
        citations: &[
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 304" },
            Citation { source: BURSTEIN_STRAUS_2016, locator: "p. 371" },
            Citation { source: TEMPERLEY_2001, locator: "p. 217" },
        ],
        provenance: "docs/design/listener-state.md, decision 6",
        add: common_chord_before_sign,
    },
    OfferRule {
        id: "offer.key_at_the_time",
        summary: "Beside a first reading offered alone once the moment has settled, offers the key in which the same \
                  chord was heard at the time.",
        citations: &[
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 298" },
            Citation { source: TEMPERLEY_2001, locator: "pp. 206–207" },
        ],
        provenance: "measured: right or written differently readings outnumber unexplained ones two to one (a1930b1)",
        add: key_at_the_time,
    },
    OfferRule {
        id: "offer.chord_at_the_time",
        summary: "Where the list has room once the moment has settled, offers the chord heard there at the time: the \
                  same harmony at another level of detail.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 102, 135, 139–140, 219" }],
        provenance: "measured: acceptable readings outnumber unexplained ones about four to one (044875e, 0b5c394)",
        add: chord_at_the_time,
    },
    OfferRule {
        id: "offer.bass_struck",
        summary: "Where the list has room, offers the first reading as heard at the beat where its bass is struck at \
                  the beat's onset as the lowest note.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 115, 134–140" }],
        provenance: "measured: acceptable 2.3 times as often as unexplained (round 49, 4e9a896); a triad's six-four \
                     so struck, judged blind, plausible at 21 of 40 judgements and wrong at 4 (tools/practical/r67/sixfour/)",
        add: bass_struck,
    },
    OfferRule {
        id: "offer.bass_at_the_moment",
        summary: "Where the list has room, offers the first reading as heard over the lowest note sounding at the \
                  moment, where that note is another member of its chord than its bass.",
        citations: &[],
        provenance: "measured: judged blind, plausible at 23 of 40 judgements and wrong at 7 (round 66, \
                     tools/practical/r66/whole/)",
        add: bass_at_the_moment,
    },
    OfferRule {
        id: "offer.tonic_arrival",
        summary: "Where the list has room, offers the first reading's chord as the tonic of its own key, where its \
                  interpretation heard the chord before it as a dominant applied to it.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 298–299" }],
        provenance: "measured: acceptable about three times as often as unexplained (round 61, a8c5115)",
        add: tonic_arrival,
    },
    OfferRule {
        id: "offer.key_held_near",
        summary: "Beside other readings, where the list has room, offers the first reading's chord in another key \
                  that its interpretation holds near the moment: one change of key placed at another chord.",
        citations: &[Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "pp. 302–303" }],
        provenance: "measured: the window of related_keys::PIVOT_WINDOW (round 55); beside other readings too (5bcd031)",
        add: key_held_near,
    },
];

/// The offer rules that place a change of key at another chord, which the readings recalled from the time leave out.
pub const PIVOT_RULES: [&str; 3] =
    ["offer.key_reached_since", "offer.common_chord_before_sign", "offer.key_held_near"];

fn related_key(heard: &Heard, pool: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    related_key_reading(heard, pool, config, offered, false)
}

fn beat_figure(heard: &Heard, _: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    beat_figure_reading(heard, offered).filter(|_| config.offer_count >= 2)
}

fn key_reached_since(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
    offered: &Offered,
) -> Option<Added> {
    related_key_reading(heard, pool, config, offered, true).filter(|_| offered.len() == 1)
}

fn common_chord_before_sign(
    heard: &Heard,
    _: &OfferPool,
    config: &OfferConfig,
    offered: &Offered,
) -> Option<Added> {
    let first = offered.first().filter(|_| config.engine.listener_state && has_room(config, offered))?;
    let added = (first.0, common_chord_reading(heard, first)?);
    Some(added).filter(|added| is_new(added, offered))
}

fn key_at_the_time(heard: &Heard, _: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    let [(_, first)] = offered else { return None };
    recalled_key_reading(heard, config, first).filter(|_| config.offer_count >= 2)
}

fn chord_at_the_time(heard: &Heard, _: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    let (_, first) = offered.first().filter(|_| has_room(config, offered))?;
    recalled_chord_reading(heard, config, first).filter(|added| is_new(added, offered))
}

fn bass_struck(heard: &Heard, _: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    struck_figure_reading(heard, offered).filter(|_| has_room(config, offered))
}

fn bass_at_the_moment(
    heard: &Heard,
    _: &OfferPool,
    config: &OfferConfig,
    offered: &Offered,
) -> Option<Added> {
    moment_bass_reading(heard, offered).filter(|_| has_room(config, offered))
}

fn tonic_arrival(heard: &Heard, pool: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    tonic_arrival_reading(heard, pool, offered).filter(|_| has_room(config, offered))
}

fn key_held_near(heard: &Heard, pool: &OfferPool, config: &OfferConfig, offered: &Offered) -> Option<Added> {
    let is_beside_others = offered.len() > 1 && has_room(config, offered);
    let added = related_key_reading(heard, pool, config, offered, true).filter(|_| is_beside_others)?;
    Some(added).filter(|added| is_new(added, offered))
}

/// A reading added, with its holder.
type Added = (KeyHypothesisId, Label);

fn has_room(config: &OfferConfig, offered: &Offered) -> bool {
    offered.len() < config.offer_count
}

fn is_new((_, label): &Added, offered: &Offered) -> bool {
    !offered.iter().any(|(_, seen)| seen == label)
}
