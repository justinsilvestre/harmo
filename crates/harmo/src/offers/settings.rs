//! The settings of the search and of what it offers, by name: the one list from which the command line reads them,
//! runs record them and sweeps vary them. What each setting does is documented on its field.

use super::config::OfferConfig;
use super::offer::COMMON_CHORD_BEFORE_SIGN;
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
        name: "grid_times",
        get: |c| switch(c.engine.reckoning.grid_times),
        set: |c, v| c.engine.reckoning.grid_times = v != 0.0,
    },
    Setting {
        name: "listener_alt_change_shared",
        get: |c| alternative_switch(c, Alternative::ChangeShared),
        set: |c, v| set_alternative(c, Alternative::ChangeShared, v != 0.0),
    },
    Setting {
        name: "listener_alt_no_kind",
        get: |c| alternative_switch(c, Alternative::NoKindRulesNothing),
        set: |c, v| set_alternative(c, Alternative::NoKindRulesNothing, v != 0.0),
    },
    Setting {
        name: "listener_alt_figure_grounds",
        get: |c| alternative_switch(c, Alternative::FigureGrounds),
        set: |c, v| set_alternative(c, Alternative::FigureGrounds, v != 0.0),
    },
    Setting {
        name: "listener_alt_dominant_change",
        get: |c| alternative_switch(c, Alternative::DominantChange),
        set: |c, v| set_alternative(c, Alternative::DominantChange, v != 0.0),
    },
    Setting {
        name: "listener_alt_implied_before",
        get: |c| alternative_switch(c, Alternative::ImpliedBefore),
        set: |c, v| set_alternative(c, Alternative::ImpliedBefore, v != 0.0),
    },
    Setting {
        name: "listener_alt_six_four_metre",
        get: |c| alternative_switch(c, Alternative::SixFourMetre),
        set: |c, v| set_alternative(c, Alternative::SixFourMetre, v != 0.0),
    },
    Setting {
        name: "listener_alt_dominant_key_lapses",
        get: |c| alternative_switch(c, Alternative::DominantKeyLapses),
        set: |c, v| set_alternative(c, Alternative::DominantKeyLapses, v != 0.0),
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
    Setting {
        name: "listener_alt_local_sign",
        get: |c| alternative_switch(c, Alternative::LocalNeedsSign),
        set: |c, v| set_alternative(c, Alternative::LocalNeedsSign, v != 0.0),
    },
    Setting {
        name: "listener_alt_keep_before",
        get: |c| alternative_switch(c, Alternative::KeepKeyBefore),
        set: |c, v| set_alternative(c, Alternative::KeepKeyBefore, v != 0.0),
    },
    Setting {
        name: "listener_alt_relative",
        get: |c| alternative_switch(c, Alternative::RelativeAnySign),
        set: |c, v| set_alternative(c, Alternative::RelativeAnySign, v != 0.0),
    },
    Setting {
        name: "listener_alt_at_arrival",
        get: |c| alternative_switch(c, Alternative::ConfirmAtArrival),
        set: |c, v| set_alternative(c, Alternative::ConfirmAtArrival, v != 0.0),
    },
    Setting {
        name: "listener_alt_fermata",
        get: |c| alternative_switch(c, Alternative::FermataNoGap),
        set: |c, v| set_alternative(c, Alternative::FermataNoGap, v != 0.0),
    },
    Setting {
        name: "listener_alt_local_return",
        get: |c| alternative_switch(c, Alternative::LocalUntilReturn),
        set: |c, v| set_alternative(c, Alternative::LocalUntilReturn, v != 0.0),
    },
    Setting {
        name: "listener_alt_diatonic_dominant",
        get: |c| alternative_switch(c, Alternative::DiatonicDominantSign),
        set: |c, v| set_alternative(c, Alternative::DiatonicDominantSign, v != 0.0),
    },
    Setting {
        name: "listener_alt_name_in_key_ended",
        get: |c| alternative_switch(c, Alternative::NameInKeyEnded),
        set: |c, v| set_alternative(c, Alternative::NameInKeyEnded, v != 0.0),
    },
    Setting {
        name: "listener_alt_awaited_whole",
        get: |c| alternative_switch(c, Alternative::AwaitedWhole),
        set: |c, v| set_alternative(c, Alternative::AwaitedWhole, v != 0.0),
    },
    Setting {
        name: "listener_alt_six_four_lasts",
        get: |c| alternative_switch(c, Alternative::SixFourLasts),
        set: |c, v| set_alternative(c, Alternative::SixFourLasts, v != 0.0),
    },
    Setting {
        name: "listener_alt_no_name_anew",
        get: |c| alternative_switch(c, Alternative::NoNameAnew),
        set: |c, v| set_alternative(c, Alternative::NoNameAnew, v != 0.0),
    },
    Setting {
        name: "listener_alt_key_at_opening",
        get: |c| alternative_switch(c, Alternative::KeyJudgedAtOpening),
        set: |c, v| set_alternative(c, Alternative::KeyJudgedAtOpening, v != 0.0),
    },
    Setting {
        name: "listener_alt_mode_by_tonic",
        get: |c| alternative_switch(c, Alternative::ModeByTonic),
        set: |c, v| set_alternative(c, Alternative::ModeByTonic, v != 0.0),
    },
    Setting {
        name: "listener_alt_picardy_major",
        get: |c| alternative_switch(c, Alternative::PicardyMajor),
        set: |c, v| set_alternative(c, Alternative::PicardyMajor, v != 0.0),
    },
    Setting {
        name: "listener_alt_line_rests",
        get: |c| alternative_switch(c, Alternative::LineRests),
        set: |c, v| set_alternative(c, Alternative::LineRests, v != 0.0),
    },
    Setting {
        name: "listener_alt_pivot_unborne",
        get: |c| alternative_switch(c, Alternative::PivotUnborne),
        set: |c, v| set_alternative(c, Alternative::PivotUnborne, v != 0.0),
    },
    Setting { name: "listener_struck_bass", get: |c| struck_bass(c), set: |c, v| set_struck_bass(c, v) },
    Setting { name: "listener_anticipation", get: |c| anticipation(c), set: |c, v| set_anticipation(c, v) },
    Setting {
        name: "listener_stop_held_only",
        get: |c| alternative_switch(c, Alternative::StopHeldOnly),
        set: |c, v| set_alternative(c, Alternative::StopHeldOnly, v != 0.0),
    },
    Setting {
        name: "listener_alt_group_after_rest",
        get: |c| alternative_switch(c, Alternative::GroupAfterRest),
        set: |c, v| set_alternative(c, Alternative::GroupAfterRest, v != 0.0),
    },
    Setting {
        name: "listener_alt_augmented_sixth_opens",
        get: |c| alternative_switch(c, Alternative::AugmentedSixthOpens),
        set: |c, v| set_alternative(c, Alternative::AugmentedSixthOpens, v != 0.0),
    },
    Setting {
        name: "listener_bass_after_rest",
        get: |c| bass_after_rest(c),
        set: |c, v| set_bass_after_rest(c, v),
    },
    Setting { name: "listener_bass_heard", get: |c| bass_heard(c), set: |c, v| set_bass_heard(c, v) },
    Setting { name: "listener_pedal_root", get: |c| pedal_root(c), set: |c, v| set_pedal_root(c, v) },
    Setting {
        name: "listener_pedal_rest_sounded",
        get: |c| pedal_rest_sounded(c),
        set: |c, v| set_pedal_rest_sounded(c, v),
    },
    Setting { name: "listener_upper_pedal", get: |c| upper_pedal(c), set: |c, v| set_upper_pedal(c, v) },
    Setting {
        name: "listener_bass_pedal_ends",
        get: |c| alternative_switch(c, Alternative::BassPedalEnds),
        set: |c, v| set_alternative(c, Alternative::BassPedalEnds, v != 0.0),
    },
    Setting {
        name: "listener_ninth_left",
        get: |c| alternative_switch(c, Alternative::NinthLeft),
        set: |c, v| set_alternative(c, Alternative::NinthLeft, v != 0.0),
    },
    Setting {
        name: "listener_resolve_in_chord",
        get: |c| resolve_in_chord(c),
        set: |c, v| set_resolve_in_chord(c, v),
    },
    Setting {
        name: "listener_change_rootless",
        get: |c| change_rootless(c),
        set: |c, v| set_change_rootless(c, v),
    },
    Setting {
        name: "listener_change_rootless_entry",
        get: |c| alternative_switch(c, Alternative::RootlessEntry),
        set: |c, v| set_alternative(c, Alternative::RootlessEntry, v != 0.0),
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
        name: "listener_tonic_bass",
        get: |c| alternative_switch(c, Alternative::TonicBass),
        set: |c, v| set_alternative(c, Alternative::TonicBass, v != 0.0),
    },
    Setting {
        name: "listener_tonic_bass_entry",
        get: |c| alternative_switch(c, Alternative::TonicBassEntry),
        set: |c, v| set_alternative(c, Alternative::TonicBassEntry, v != 0.0),
    },
    Setting {
        name: "listener_alt_lowered_seventh",
        get: |c| alternative_switch(c, Alternative::LoweredSeventhPoints),
        set: |c, v| set_alternative(c, Alternative::LoweredSeventhPoints, v != 0.0),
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
        name: "listener_sign_chromatic_tone",
        get: |c| alternative_switch(c, Alternative::SignChromaticTone),
        set: |c, v| set_alternative(c, Alternative::SignChromaticTone, v != 0.0),
    },
    Setting {
        name: "listener_alt_opening_chromatic",
        get: |c| alternative_switch(c, Alternative::OpeningChromaticTone),
        set: |c, v| set_alternative(c, Alternative::OpeningChromaticTone, v != 0.0),
    },
    Setting {
        name: "listener_alt_opening_tonicization",
        get: |c| alternative_switch(c, Alternative::OpeningTonicization),
        set: |c, v| set_alternative(c, Alternative::OpeningTonicization, v != 0.0),
    },
    Setting {
        name: "listener_alt_opening_local_ambiguous",
        get: |c| alternative_switch(c, Alternative::OpeningLocalAmbiguous),
        set: |c, v| set_alternative(c, Alternative::OpeningLocalAmbiguous, v != 0.0),
    },
    Setting {
        name: "listener_offer_by_root",
        get: |c| alternative_switch(c, Alternative::OfferByRoot),
        set: |c, v| set_alternative(c, Alternative::OfferByRoot, v != 0.0),
    },
    Setting {
        name: "listener_tonic_arrival",
        get: |c| alternative_switch(c, Alternative::TonicArrivalProposed),
        set: |c, v| set_alternative(c, Alternative::TonicArrivalProposed, v != 0.0),
    },
    Setting {
        name: "listener_resolution_named",
        get: |c| resolution_named(c),
        set: |c, v| set_resolution_named(c, v),
    },
    Setting {
        name: "chord_entry",
        get: |c| switch(c.engine.chord_entry),
        set: |c, v| c.engine.chord_entry = v != 0.0,
    },
    Setting {
        name: "key_entry_sign",
        get: |c| switch(c.engine.key_entry_sign),
        set: |c, v| c.engine.key_entry_sign = v != 0.0,
    },
    Setting {
        name: "safety_stop",
        get: |c| c.engine.safety_stop as f64,
        set: |c, v| c.engine.safety_stop = v as usize,
    },
    Setting { name: "offer_lag", get: |c| c.offer_lag, set: |c, v| c.offer_lag = v },
    Setting { name: "settled_lag", get: |c| c.settled_lag, set: |c, v| c.settled_lag = v },
    Setting {
        name: "listener_rehear",
        get: |c| c.engine.listener_rehear as f64,
        set: |c, v| c.engine.listener_rehear = v as u8,
    },
    Setting {
        name: "listener_key_set",
        get: |c| switch(c.engine.listener_key_set),
        set: |c, v| c.engine.listener_key_set = v != 0.0,
    },
    Setting {
        name: "listener_order",
        get: |c| c.engine.listener_order.setting(),
        set: |c, v| c.engine.listener_order = crate::engine::search::listener::order::Order::from_setting(v),
    },
    Setting {
        name: COMMON_CHORD_BEFORE_SIGN,
        get: |c| switch(c.common_chord_before_sign),
        set: |c, v| c.common_chord_before_sign = v != 0.0,
    },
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

/// The reading of the bass before after a rest in the bass's line: 0, the lowest note of the slice before; 1, no
/// note; 2, the line's last note where the bass is struck again at its pitch, and no note otherwise.
fn bass_after_rest(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::BassPedalRest), is(Alternative::BassAfterRest)) {
        (true, _) => 2.0,
        (false, true) => 1.0,
        (false, false) => 0.0,
    }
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

fn bass_heard(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::BassHeardAnyPart), is(Alternative::BassHeardSamePart)) {
        (true, _) => 2.0,
        (false, true) => 1.0,
        (false, false) => 0.0,
    }
}

fn set_bass_heard(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::BassHeardSamePart, value == 1.0);
    set_alternative(config, Alternative::BassHeardAnyPart, value == 2.0);
}

fn pedal_rest_sounded(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::PedalRestSounded), is(Alternative::PedalRestRoot)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn change_rootless(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::ChangeRootless), is(Alternative::ChangeSeventhRootless)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_change_rootless(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ChangeRootless, value != 0.0);
    set_alternative(config, Alternative::ChangeSeventhRootless, value == 2.0);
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

fn set_pedal_rest_sounded(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::PedalRestSounded, value != 0.0);
    set_alternative(config, Alternative::PedalRestRoot, value == 2.0);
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

fn resolution_named(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u128 != 0;
    match (is(Alternative::ResolutionApproached), is(Alternative::ResolutionOverTriad)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, true) => 3.0,
        (false, false) => 0.0,
    }
}

fn set_resolution_named(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::ResolutionApproached, value == 1.0 || value == 2.0);
    set_alternative(config, Alternative::ResolutionOverTriad, value == 2.0 || value == 3.0);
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

fn set_bass_after_rest(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::BassAfterRest, value == 1.0);
    set_alternative(config, Alternative::BassPedalRest, value == 2.0);
}
