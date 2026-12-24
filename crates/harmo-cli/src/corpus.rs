//! Loads the benchmark pieces that the command line names: the sets, with their aliases expanded,
//! narrowed by `--pieces` and `--limit`.

use crate::args::Args;
use harmo_bench::manifest::{Manifest, ManifestPiece};
use harmo_bench::runner::{BenchPiece, load_pieces};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// A piece that could not be loaded: its id and the reason.
pub type LoadFailure = (String, String);

/// The AugmentedNet modules, which the test and dev aliases report one by one.
const ANET_MODULES: &[&str] = &["wir", "abc_dcml", "mps", "wirwtc", "haydnsun", "tavern", "bps"];
/// The When in Rome categories whose pieces belong to no AugmentedNet module.
const OTHER_CATEGORIES: &[&str] =
    &["early_choral", "keyboard_other", "openscore-liedercorpus", "textbooks", "variations_and_grounds"];

pub fn load(args: &Args, sets: &[String]) -> Result<Vec<BenchPiece>, String> {
    load_with_failures(args, sets).map(|(pieces, _)| pieces)
}

/// Loads the pieces of the given sets, and also returns the ids of those that failed, with the reason.
pub fn load_with_failures(
    args: &Args,
    sets: &[String],
) -> Result<(Vec<BenchPiece>, Vec<LoadFailure>), String> {
    let manifest = manifest(args)?;
    let selected = select(args, &manifest, sets)?;
    let started = Instant::now();
    let (pieces, errors) = load_pieces(&manifest, &selected);
    for (id, error) in &errors {
        eprintln!("could not load {id}: {error}");
    }
    eprintln!(
        "loaded {} pieces in {:.2}s ({} failed)",
        pieces.len(),
        started.elapsed().as_secs_f64(),
        errors.len()
    );
    Ok((pieces, errors))
}

/// Reads the manifest of the corpus in `--data`.
pub fn manifest(args: &Args) -> Result<Manifest, String> {
    Manifest::load(Path::new(args.value("data").unwrap_or("data")))
}

/// Returns the pieces of the given sets, narrowed by `--pieces` and `--limit`.
pub fn select<'a>(
    args: &Args,
    manifest: &'a Manifest,
    sets: &[String],
) -> Result<Vec<&'a ManifestPiece>, String> {
    let mut selected = manifest.select(sets);
    if let Some(path) = args.value("pieces") {
        let ids = read_piece_ids(path)?;
        selected.retain(|p| ids.contains(&p.id));
    }
    if let Some(limit) = args.number("limit")? {
        selected.truncate(limit as usize);
    }
    Ok(selected)
}

/// Reads a file of piece ids, one to a line.
fn read_piece_ids(path: &str) -> Result<std::collections::HashSet<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

/// Expands the aliases "test", "dev" and "tune" into a set and its per-corpus subsets.
pub fn expand_sets(names: &[String], default: &[&str]) -> Vec<String> {
    let names: Vec<String> =
        if names.is_empty() { default.iter().map(|s| s.to_string()).collect() } else { names.to_vec() };
    let with_subsets = |set: &str, subsets: &[&[&str]]| {
        let subsets = subsets.iter().flat_map(|group| group.iter()).map(|s| format!("{set}-{s}"));
        std::iter::once(set.to_string()).chain(subsets).collect::<Vec<_>>()
    };
    let expand = |name: &String| match name.as_str() {
        "test" => with_subsets("anet-test", &[ANET_MODULES]),
        "dev" => with_subsets("anet-validation", &[ANET_MODULES]),
        "tune" => with_subsets("tune", &[ANET_MODULES, OTHER_CATEGORIES]),
        _ => vec![name.clone()],
    };
    names.iter().flat_map(expand).collect()
}

/// Returns the seconds since the Unix epoch, with which saved runs are named.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
