//! The settings of the search and of what it offers, by name: the one list from which the command line reads them,
//! runs record them and sweeps vary them. What each setting does is documented on its field.

use super::config::OfferConfig;
use super::offer::OFFER_RULES;
use crate::engine::chord::hooks::RivalKind;
use crate::engine::search::listener::alternative::Alternative;
use crate::engine::setting::Setting;
use crate::score::meter::ShortMeasures;

/// Every setting of the search and of the offers, in the order runs list them.
pub const SETTINGS: &[Setting<OfferConfig>] = &[
    Setting {
        name: "beam",
        get: |c| c.engine.beam_width as f64,
        set: |c, v| c.engine.beam_width = v as usize,
    },
    Setting {
        name: "beam_margin",
        get: |c| f64::from(c.engine.beam_margin),
        set: |c, v| c.engine.beam_margin = v as f32,
    },
    Setting {
        name: "each_key",
        get: |c| switch(c.engine.each_key),
        set: |c, v| c.engine.each_key = v != 0.0,
    },
    Setting {
        name: "hearings_per_key",
        get: |c| c.engine.hearings_per_key as f64,
        set: |c, v| c.engine.hearings_per_key = v as usize,
    },
    Setting {
        name: "chord_hypotheses",
        get: |c| c.engine.chord_hypothesis_width as f64,
        set: |c, v| c.engine.chord_hypothesis_width = v as usize,
    },
    Setting {
        name: "candidates",
        get: |c| c.engine.candidate_limit as f64,
        set: |c, v| c.engine.candidate_limit = v as usize,
    },
    Setting {
        name: "hold_by_evidence",
        get: |c| switch(c.engine.hold_by_evidence),
        set: |c, v| {
            c.engine.hold_by_evidence = v != 0.0;
            if v != 0.0 {
                c.engine.detail = crate::engine::search::DetailConfig::OFF;
            }
        },
    },
    Setting {
        name: "listener_state",
        get: |c| switch(c.engine.listener_state),
        set: |c, v| {
            let on = v != 0.0;
            c.engine.listener_state = on;
            if on {
                c.engine.hold_by_evidence = true;
                c.engine.detail = crate::engine::search::DetailConfig::OFF;
                c.engine.contradiction_test = 3;
                c.engine.chord_entry = true;
                c.engine.key_entry_sign = true;
                c.engine.listener_key_set = true;
                // Trial settings that passed every check together and were judged right where they act; their own
                // options, read after this one, still turn them off.
                set_alternative(c, Alternative::SignChromaticTone, true);
                set_bass_after_rest(c, 2.0);
                set_pedal_rest_sounded(c, 2.0);
            }
        },
    },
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
        name: "listener_change_rootless",
        get: |c| change_rootless(c),
        set: |c, v| set_change_rootless(c, v),
    },
    Setting {
        name: "listener_change_struck_earlier",
        get: |c| alternative_switch(c, Alternative::ChangeStruckEarlier),
        set: |c, v| set_alternative(c, Alternative::ChangeStruckEarlier, v != 0.0),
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
        name: "chord_entry",
        get: |c| switch(c.engine.chord_entry),
        set: |c, v| c.engine.chord_entry = v != 0.0,
    },
    Setting {
        name: "contradiction_test",
        get: |c| f64::from(c.engine.contradiction_test),
        set: |c, v| c.engine.contradiction_test = v as u8,
    },
    Setting {
        name: "key_entry_sign",
        get: |c| switch(c.engine.key_entry_sign),
        set: |c, v| c.engine.key_entry_sign = v != 0.0,
    },
    Setting {
        name: "cloud_keys",
        get: |c| switch(c.engine.cloud_keys),
        set: |c, v| c.engine.cloud_keys = v != 0.0,
    },
    Setting {
        name: "cloud_keys_own",
        get: |c| switch(c.engine.cloud_keys_own),
        set: |c, v| c.engine.cloud_keys_own = v != 0.0,
    },
    Setting {
        name: "cloud_members_held",
        get: |c| switch(c.engine.cloud_members_held),
        set: |c, v| c.engine.cloud_members_held = v != 0.0,
    },
    Setting {
        name: "cloud_changes",
        get: |c| switch(c.engine.cloud_changes),
        set: |c, v| c.engine.cloud_changes = v != 0.0,
    },
    Setting {
        name: "cloud_keys_common",
        get: |c| switch(c.engine.cloud_keys_common),
        set: |c, v| c.engine.cloud_keys_common = v != 0.0,
    },
    Setting {
        name: "cloud_carry",
        get: |c| switch(c.engine.cloud_carry),
        set: |c, v| c.engine.cloud_carry = v != 0.0,
    },
    Setting {
        name: "cloud_chords",
        get: |c| switch(c.engine.cloud_chords),
        set: |c, v| c.engine.cloud_chords = v != 0.0,
    },
    Setting {
        name: "safety_stop",
        get: |c| c.engine.safety_stop as f64,
        set: |c, v| c.engine.safety_stop = v as usize,
    },
    Setting {
        name: "history_window",
        get: |c| c.engine.history_window,
        set: |c, v| c.engine.history_window = v,
    },
    Setting {
        name: "hearing_parent_margin",
        get: |c| f64::from(c.engine.hearing_parent_margin),
        set: |c, v| c.engine.hearing_parent_margin = v as f32,
    },
    Setting {
        name: "merged_margin",
        get: |c| f64::from(c.engine.merged_margin),
        set: |c, v| c.engine.merged_margin = v as f32,
    },
    // A negative value leaves the setting unset.
    Setting {
        name: "merged_kin",
        get: |c| c.engine.merged_kin.map_or(-1.0, f64::from),
        set: |c, v| c.engine.merged_kin = (v >= 0.0).then_some(v as u8),
    },
    Setting {
        name: "seventh_parent_margin",
        get: |c| f64::from(c.engine.seventh_parent_margin),
        set: |c, v| c.engine.seventh_parent_margin = v as f32,
    },
    Setting {
        name: "seventh_parent_detail",
        get: |c| is_detail(c.engine.seventh_parent_kind),
        set: |c, v| c.engine.seventh_parent_kind = RivalKind::from_param(v),
    },
    Setting {
        name: "seventh_parent_omits",
        get: |c| f64::from(c.engine.seventh_parent_omits),
        set: |c, v| c.engine.seventh_parent_omits = v as u8,
    },
    Setting { name: "offer_count", get: |c| c.offer_count as f64, set: |c, v| c.offer_count = v as usize },
    Setting {
        name: "offer_margin",
        get: |c| f64::from(c.offer_margin),
        set: |c, v| c.offer_margin = v as f32,
    },
    Setting { name: "offer_lag", get: |c| c.offer_lag, set: |c, v| c.offer_lag = v },
    Setting { name: "settled_lag", get: |c| c.settled_lag, set: |c, v| c.settled_lag = v },
    Setting {
        name: "key_offer_margin",
        get: |c| f64::from(c.key_offer_margin),
        set: |c, v| c.key_offer_margin = v as f32,
    },
    Setting {
        name: "chord_offer_margin",
        get: |c| f64::from(c.chord_offer_margin),
        set: |c, v| c.chord_offer_margin = v as f32,
    },
    Setting {
        name: "numeral_offer_margin",
        get: |c| f64::from(c.numeral_offer_margin),
        set: |c, v| c.numeral_offer_margin = v as f32,
    },
    Setting {
        name: "interpretive_margin",
        get: |c| f64::from(c.interpretive_margin),
        set: |c, v| c.interpretive_margin = v as f32,
    },
    // A negative value leaves the setting unset.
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
        name: "texture_analysis",
        get: |c| switch(c.engine.texture_analysis),
        set: |c, v| c.engine.texture_analysis = v != 0.0,
    },
    Setting {
        name: "offer_by_states",
        get: |c| switch(c.offer_by_states),
        set: |c, v| c.offer_by_states = v != 0.0,
    },
    Setting {
        name: "merged_offers",
        get: |c| c.merged_offers.map_or(-1.0, |n| n as f64),
        set: |c, v| c.merged_offers = (v >= 0.0).then_some(v as usize),
    },
];

/// Returns the name of every setting, the offer rules' switches last.
pub fn setting_names() -> impl Iterator<Item = &'static str> {
    SETTINGS.iter().map(|setting| setting.name).chain(OFFER_RULES.iter().map(|rule| rule.id))
}

/// Returns every setting with its value, each offer rule as 1 when it is switched on and 0 when off.
pub fn settings_of(config: &OfferConfig) -> impl Iterator<Item = (&'static str, f64)> + '_ {
    let settings = SETTINGS.iter().map(|setting| (setting.name, (setting.get)(config)));
    let switches =
        OFFER_RULES.iter().enumerate().map(|(index, rule)| (rule.id, switch(config.offers_by(index))));
    settings.chain(switches)
}

/// Sets the setting that `name` names, an offer rule being switched off by 0 and on by any other value,
/// and reports whether there is one.
pub fn set_setting(config: &mut OfferConfig, name: &str, value: f64) -> bool {
    if let Some(setting) = SETTINGS.iter().find(|setting| setting.name == name) {
        (setting.set)(config, value);
        return true;
    }
    let index = OFFER_RULES.iter().position(|rule| rule.id == name);
    index.map(|index| config.switch_offer_rule(index, value != 0.0)).is_some()
}

fn switch(on: bool) -> f64 {
    f64::from(u8::from(on))
}

/// Returns 1 for the `Detail` kind and 0 for the `Reading` kind, as `RivalKind::from_param` reads them.
fn is_detail(kind: RivalKind) -> f64 {
    switch(kind == RivalKind::Detail)
}

fn alternative_switch(config: &OfferConfig, alternative: Alternative) -> f64 {
    switch(config.engine.listener_alternatives & alternative as u64 != 0)
}

fn set_alternative(config: &mut OfferConfig, alternative: Alternative, on: bool) {
    let bits = &mut config.engine.listener_alternatives;
    *bits = if on { *bits | alternative as u64 } else { *bits & !(alternative as u64) };
}

/// The reading of the bass before after a rest in the bass's line: 0, the lowest note of the slice before; 1, no
/// note; 2, the line's last note where the bass is struck again at its pitch, and no note otherwise.
fn bass_after_rest(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
    match (is(Alternative::BassPedalRest), is(Alternative::BassAfterRest)) {
        (true, _) => 2.0,
        (false, true) => 1.0,
        (false, false) => 0.0,
    }
}

fn change_outlasts(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
    match (is(Alternative::ChangeOutlasts), is(Alternative::ChangeOutlastsTwice)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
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
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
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
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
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
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
    match (is(Alternative::PedalRestSounded), is(Alternative::PedalRestRoot)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn change_rootless(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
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

fn set_pedal_rest_sounded(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::PedalRestSounded, value != 0.0);
    set_alternative(config, Alternative::PedalRestRoot, value == 2.0);
}

fn upper_pedal(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
    match (is(Alternative::UpperPedalEnds), is(Alternative::UpperPedalEndsAtChange)) {
        (true, true) => 2.0,
        (true, false) => 1.0,
        (false, _) => 0.0,
    }
}

fn set_upper_pedal(config: &mut OfferConfig, value: f64) {
    set_alternative(config, Alternative::UpperPedalEnds, value != 0.0);
    set_alternative(config, Alternative::UpperPedalEndsAtChange, value == 2.0);
}

fn pedal_root(config: &OfferConfig) -> f64 {
    let bits = config.engine.listener_alternatives;
    let is = |alternative: Alternative| bits & alternative as u64 != 0;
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
