//! The settings of the search and of what it offers, by name: the one list from which the command line reads them,
//! runs record them and sweeps vary them. What each setting does is documented on its field.

use super::config::OfferConfig;
use crate::engine::search::listener::alternative::Alternative;
use crate::engine::setting::Setting;
use crate::score::meter::ShortMeasures;

/// Every setting of the search and of the offers, in the order runs list them.
pub const SETTINGS: &[Setting<OfferConfig>] = &[
    Setting {
        name: "short_measures",
        get: |c| c.engine.reckoning.short_measures as u8 as f64,
        set: |c, v| c.engine.reckoning.short_measures = ShortMeasures::from_value(v),
    },
    Setting {
        name: "listener_alt_change_shared",
        get: |c| alternative_switch(c, Alternative::ChangeShared),
        set: |c, v| set_alternative(c, Alternative::ChangeShared, v != 0.0),
    },
    Setting {
        name: "listener_alt_figure_grounds",
        get: |c| alternative_switch(c, Alternative::FigureGrounds),
        set: |c, v| set_alternative(c, Alternative::FigureGrounds, v != 0.0),
    },
    Setting {
        name: "listener_alt_first_chord",
        get: |c| alternative_switch(c, Alternative::FirstChordKey),
        set: |c, v| set_alternative(c, Alternative::FirstChordKey, v != 0.0),
    },
    Setting {
        name: "listener_alt_opening",
        get: |c| alternative_switch(c, Alternative::OpeningTonicDominant),
        set: |c, v| set_alternative(c, Alternative::OpeningTonicDominant, v != 0.0),
    },
    Setting { name: "listener_struck_bass", get: |c| struck_bass(c), set: |c, v| set_struck_bass(c, v) },
    Setting { name: "listener_anticipation", get: |c| anticipation(c), set: |c, v| set_anticipation(c, v) },
    Setting {
        name: "listener_stop_held_only",
        get: |c| alternative_switch(c, Alternative::StopHeldOnly),
        set: |c, v| set_alternative(c, Alternative::StopHeldOnly, v != 0.0),
    },
    Setting { name: "listener_pedal_root", get: |c| pedal_root(c), set: |c, v| set_pedal_root(c, v) },
    Setting { name: "listener_upper_pedal", get: |c| upper_pedal(c), set: |c, v| set_upper_pedal(c, v) },
    Setting {
        name: "listener_resolve_in_chord",
        get: |c| resolve_in_chord(c),
        set: |c, v| set_resolve_in_chord(c, v),
    },
    Setting {
        name: "listener_change_struck_earlier",
        get: |c| change_struck_earlier(c),
        set: |c, v| set_change_struck_earlier(c, v),
    },
    Setting {
        name: "listener_change_seventh_quality",
        get: |c| alternative_switch(c, Alternative::ChangeSeventhQuality),
        set: |c, v| set_alternative(c, Alternative::ChangeSeventhQuality, v != 0.0),
    },
    Setting {
        name: "listener_change_outlasts",
        get: |c| change_outlasts(c),
        set: |c, v| set_change_outlasts(c, v),
    },
    Setting {
        name: "listener_change_unsettled",
        get: |c| change_unsettled(c),
        set: |c, v| set_change_unsettled(c, v),
    },
    Setting {
        name: "listener_sign_within_chord",
        get: |c| alternative_switch(c, Alternative::SignWithinChord),
        set: |c, v| set_alternative(c, Alternative::SignWithinChord, v != 0.0),
    },
    Setting {
        name: "listener_sign_from_chord_start",
        get: |c| alternative_switch(c, Alternative::SignFromChordStart),
        set: |c, v| set_alternative(c, Alternative::SignFromChordStart, v != 0.0),
    },
    Setting {
        name: "listener_offer_by_root",
        get: |c| alternative_switch(c, Alternative::OfferByRoot),
        set: |c, v| set_alternative(c, Alternative::OfferByRoot, v != 0.0),
    },
    Setting {
        name: "safety_stop",
        get: |c| c.engine.safety_stop as f64,
        set: |c, v| c.engine.safety_stop = v as usize,
    },
    Setting { name: "offer_lag", get: |c| c.offer_lag, set: |c, v| c.offer_lag = v },
    Setting { name: "settled_lag", get: |c| c.settled_lag, set: |c, v| c.settled_lag = v },
    Setting {
        name: "texture_analysis",
        get: |c| switch(c.engine.texture_analysis),
        set: |c, v| c.engine.texture_analysis = v != 0.0,
    },
];

/// Returns the name of every setting.
pub fn setting_names() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().map(|setting| setting.name)
}

/// Returns every setting with its value, a switch as 1 when on and 0 when off.
pub fn settings_of(config: &OfferConfig) -> impl Iterator<Item = (&'static str, f64)> + '_ {
    SETTINGS.iter().map(|setting| (setting.name, (setting.get)(config)))
}

/// Sets the setting that `name` names, a switch being switched off by 0 and on by any other value, and reports
/// whether there is one.
pub fn set_setting(config: &mut OfferConfig, name: &str, value: f64) -> bool {
    let setting = SETTINGS.iter().find(|setting| setting.name == name);
    setting.map(|setting| (setting.set)(config, value)).is_some()
}

fn switch(on: bool) -> f64 {
    f64::from(u8::from(on))
}

fn alternative_switch(config: &OfferConfig, alternative: Alternative) -> f64 {
    switch(config.engine.listener_alternatives & alternative as u128 != 0)
}

fn set_alternative(config: &mut OfferConfig, alternative: Alternative, on: bool) {
    let bits = &mut config.engine.listener_alternatives;
    *bits = if on { *bits | alternative as u128 } else { *bits & !(alternative as u128) };
}

fn change_outlasts(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::ChangeOutlasts), is(Alternative::ChangeOutlastsTwice)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

/// Where a struck bass outside the chord is no neighbor tone, appoggiatura, escape tone or incomplete neighbor: 0,
/// nowhere; 1, on a half-bar or downbeat; 2, on any beat.
fn struck_bass(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::StruckBass), is(Alternative::StruckBassBeat)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_struck_bass(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::StruckBass, value != 0.0);
    set_alternative(config, Alternative::StruckBassBeat, value == 2.0);
}

/// Which conditions an anticipation must meet: 0, none; 1, it comes on a weaker beat than the note its line moves
/// to, and not where the chord begins; 2, it awaits the next chord; 3, both.
fn anticipation(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    f64::from(
        u8::from(is(Alternative::AnticipationTimed)) + 2 * u8::from(is(Alternative::AnticipationAwaits)),
    )
}

fn set_anticipation(config: &mut OfferConfig, value: f64) {
    let value = value as u8;
    set_alternative(config, Alternative::AnticipationTimed, value & 1 != 0);
    set_alternative(config, Alternative::AnticipationAwaits, value & 2 != 0);
}

fn set_change_outlasts(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ChangeOutlasts, value != 0.0);
    set_alternative(config, Alternative::ChangeOutlastsTwice, value == 2.0);
}

/// Whether a kept chord's change must settle before its history opens a new chord: 0, no; 1, every change; 2,
/// every change but one over a held bass; 3, only a change over a bass come by step; 4, every change but one at the
/// chord's first slice; 5, as 4, with a bass that leaves by step in either direction letting the history go on.
fn change_unsettled(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    let exempt = (is(Alternative::ChangeUnsettledHeld), is(Alternative::ChangeUnsettledStart));
    match (is(Alternative::ChangeUnsettled), exempt, is(Alternative::ChangeUnsettledStepAny)) {
        (false, _, _) => 0.0,
        (true, (false, true), true) => 5.0,
        (true, (false, false), _) => 1.0,
        (true, (true, false), _) => 2.0,
        (true, (true, true), _) => 3.0,
        (true, (false, true), false) => 4.0,
    }
}

fn set_change_unsettled(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ChangeUnsettled, value != 0.0);
    set_alternative(config, Alternative::ChangeUnsettledHeld, value == 2.0 || value == 3.0);
    set_alternative(config, Alternative::ChangeUnsettledStart, value == 3.0 || value == 4.0 || value == 5.0);
    set_alternative(config, Alternative::ChangeUnsettledStepAny, value == 5.0);
}

fn change_struck_earlier(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::ChangeStruckEarlier), is(Alternative::ChangeStruckApart)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_change_struck_earlier(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ChangeStruckEarlier, value != 0.0);
    set_alternative(config, Alternative::ChangeStruckApart, value == 2.0);
}

fn upper_pedal(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    let above = is(Alternative::UpperPedalAboveBass);
    match (is(Alternative::UpperPedalEnds), is(Alternative::UpperPedalEndsAtChange)) {
        (true, true) if above => 4.0,
        (true, false) if above => 3.0,
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_upper_pedal(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::UpperPedalEnds, value != 0.0);
    set_alternative(config, Alternative::UpperPedalEndsAtChange, value == 2.0 || value == 4.0);
    set_alternative(config, Alternative::UpperPedalAboveBass, value >= 3.0);
}

/// Where a nonchord tone must resolve (decision 10): 0, to a member or to a nonchord tone of any kind while the chord
/// goes on, and anywhere once it has changed; 1, a neighbor tone, suspension, retardation or appoggiatura within its
/// chord (`ResolveInChord`); 2, as 1, and a nonchord tone to another only in the figures the sources name, an
/// accented one to a member, a run of passing tones reaching a member within the chord (`ResolveToMember`).
fn resolve_in_chord(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::ResolveInChord), is(Alternative::ResolveToMember)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_resolve_in_chord(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ResolveInChord, value != 0.0);
    set_alternative(config, Alternative::ResolveToMember, value == 2.0);
}

fn pedal_root(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::PedalRoot), is(Alternative::PedalRootFromStart)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_pedal_root(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::PedalRoot, value != 0.0);
    set_alternative(config, Alternative::PedalRootFromStart, value == 2.0);
}
