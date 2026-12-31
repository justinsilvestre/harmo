//! Command-line entry point: `harmo analyze | view | explain | table | bench | compare-runs | differences | results | sweep | inspect | judged | doubtful | labelfit | rules`
//! and the probes.

use harmo_cli::args::Args;
use harmo_cli::config::eval_config;
use harmo_cli::corpus::expand_sets;
use harmo_cli::overrides::load_overrides;
use harmo_cli::probe;
use harmo_cli::usage::USAGE;

fn main() {
    let args = Args::parse(std::env::args().skip(1));
    if args.wants_help() {
        println!("{USAGE}");
        return;
    }
    let result = match args.command() {
        Some("analyze") => harmo_cli::analyze::run(&args),
        Some("view") => harmo_cli::view::run(&args),
        Some("explain") => harmo_cli::explain::run(&args),
        Some("bench") => harmo_cli::bench::run(&args),
        Some("compare-runs") => harmo_cli::compare_runs::run(&args),
        Some("differences") => harmo_cli::differences::run(&args),
        Some("practical-sample") => harmo_cli::practical_sample::run(&args),
        Some("probe-cadences") => probe::cadences::run(&args),
        Some("probe-drops") => probe::drops::run(&args),
        Some("probe-added-keys") => probe::added_keys::run(&args),
        Some("probe-home-named") => probe::home_named::run(&args),
        Some("probe-layer-offers") => probe::layer_offers::run(&args),
        Some("probe-accounts") => probe::accounts::run(&args),
        Some("probe-chord-grounds") => probe::chord_grounds::run(&args),
        Some("probe-key-accounts") => probe::key_accounts::run(&args),
        Some("probe-stretches") => probe::stretches::run(&args),
        Some("probe-key-play") => probe::key_play::run(&args),
        Some("probe-slices-again") => probe::slices_again::run(&args),
        Some("probe-texture") => probe::texture::run(&args),
        Some("probe-key-signs") => probe::key_signs::run(&args),
        Some("probe-nonchord-tones") => probe::nonchord_tones::run(&args),
        Some("results") => harmo_cli::results::run(&args),
        Some("invariance") => harmo_cli::invariance::run(&args),
        Some("sweep") => harmo_cli::sweep::run(&args),
        Some("inspect") => {
            load_overrides(&args).and_then(|w| harmo_cli::inspect::run(&args, &w, &eval_config(&args)?))
        }
        Some("table") => harmo_cli::table::run(&args),
        Some("judged") => harmo_cli::judged::run(&args),
        Some("doubtful") => harmo_cli::doubtful::run(&args),
        Some("notes") => harmo_cli::notes::run(&args),
        Some("labelfit") => harmo_cli::labelfit::run(&args, &expand_sets(&args.values("set"), &[])),
        Some("rules") => {
            harmo_cli::analyze::print_rules();
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
