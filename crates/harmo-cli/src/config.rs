//! The settings of the search, the offers and the judging that the commands read from the command line.

use crate::args::Args;
use crate::overrides::load_files;
use harmo_bench::equivalence::{Credit, Equivalences};
use harmo_bench::runner::{BenchPiece, EvalConfig};
use harmo_bench::settings::{is_setting, set_setting, setting_names};

/// Reads the engine, offer and judging settings that `bench` and the commands that search a score take.
///
/// Each setting is taken from its option, as `--beam-margin 3`, or else from `--weights` or `--params`,
/// as `"beam_margin": 3`, or else keeps its default.
pub fn eval_config(args: &Args) -> Result<EvalConfig, String> {
    if args.has("detail") && args.positional(0).is_some_and(|value| value.parse::<f64>().is_ok()) {
        return Err("--detail takes no value".into());
    }
    let mut config = EvalConfig {
        equivalences: equivalences(args)?,
        measure_offer_delays: args.has("offer-delays"),
        measure_calibration: args.has("calibration"),
        measure_cadences: args.has("cadences"),
        before_piece: Some(install_probes),
        ..EvalConfig::default()
    };
    let in_files = load_files(args)?.into_iter().filter(|(name, _)| is_setting(name));
    for (name, value) in in_files {
        set_setting(&mut config, &name, f64::from(value));
    }
    for name in setting_names() {
        if let Some(value) = option_value(args, &name.replace('_', "-"))? {
            set_setting(&mut config, name, value);
        }
    }
    Ok(config)
}

/// Reads an option as a number, a switch given without a value as 1.
fn option_value(args: &Args, option: &str) -> Result<Option<f64>, String> {
    if args.value(option) == Some("true") {
        return Ok(Some(1.0));
    }
    args.number(option)
}

/// Gives the probe rules that the command line adds, if any, the expert labels of a piece about to be analyzed.
fn install_probes(piece: &BenchPiece) {
    harmo_probes::oracle::install(piece);
    harmo_probes::expert_context::install(piece);
}

/// Returns every equivalence except those named by `--without-equivalence`.
pub fn equivalences(args: &Args) -> Result<Equivalences, String> {
    let without = |set: Equivalences, name: &String| {
        let credit =
            Credit::named(name).ok_or(format!("--without-equivalence: no equivalence named {name}"))?;
        Ok(set.without(credit))
    };
    args.values("without-equivalence").iter().try_fold(Equivalences::ALL, without)
}
