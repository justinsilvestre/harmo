//! The `view` command: writes a page that shows a score with its analysis.

pub mod base64;
pub mod corpus_title;
pub mod expert;
pub mod outline;
pub mod page;
pub mod tempo;

use crate::args::Args;
use crate::table::experts::ExpertReadings;
use crate::table::{search_recording, tables};
use corpus_title::corpus_title;
use expert::{EngineReading, ExpertOutput, load_expert, piece_of_score};
use harmo::score::model::Score;
use harmo::score::musicxml::{is_compressed, parse_musicxml, read_musicxml_text};
use harmo_bench::manifest::{Manifest, ManifestPiece};
use outline::{outline, title_of};
use page::{EmbeddedScore, PageAnalyses, default_verovio_url, render_page};
use std::path::Path;
use tempo::tempos_of;

pub fn run(args: &Args) -> Result<(), String> {
    let path = Path::new(args.positional(0).ok_or("view needs a score path")?);
    let out = args.value("out").ok_or("view needs --out PAGE.html")?;
    let text = read_musicxml_text(path)?;
    let score = first_bars(args, parse_musicxml(&text)?)?;
    let search = search_recording(args, &score)?;
    let analysis = search.output(&score);
    let engine = EngineReading { analysis: &search.analysis, config: &search.config };
    let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")));
    let piece = manifest.as_ref().ok().and_then(|manifest| piece_of_score(manifest, path));
    let expert = if args.has("expert") { Some(expert_of(&manifest, piece, path, &engine)?) } else { None };
    let title = args.value("title").map(String::from).or_else(|| piece.and_then(corpus_title));
    let title = title.or_else(|| title_of(&text)).unwrap_or_else(|| file_stem(path));
    let outline = outline(&score, title, tempos_of(&text, &score.measures));
    let compressed = is_compressed(path);
    let bytes = if compressed { read_bytes(path)? } else { text.into_bytes() };
    let embedded = EmbeddedScore { bytes: &bytes, is_compressed: compressed };
    let verovio = args.value("verovio").map(String::from).unwrap_or_else(default_verovio_url);
    let named = match args.has("expert") {
        true => ExpertReadings::of_score(args, path, &score),
        false => ExpertReadings::default(),
    };
    let every_moment: Vec<usize> = (0..search.slices.len()).collect();
    let table =
        tables((&search, &search.config.offers.settled()), &score, &every_moment, (&[], &named, false));
    let analyses = PageAnalyses { engine: &analysis, expert: expert.as_ref(), table: &table };
    let page = render_page(&analyses, &outline, &embedded, &verovio)?;
    std::fs::write(out, page).map_err(|e| format!("{out}: {e}"))
}

/// Returns the score cut off after the bars that `--bars N` asks for, or the whole score without it.
fn first_bars(args: &Args, score: Score) -> Result<Score, String> {
    Ok(match args.number("bars")? {
        Some(bars) => score.first_bars(bars as usize),
        None => score,
    })
}

/// Loads the expert analyses of the corpus piece whose score is at `path`, found as `piece` in the manifest,
/// and compares the engine's reading with them.
fn expert_of(
    manifest: &Result<Manifest, String>,
    piece: Option<&ManifestPiece>,
    path: &Path,
    engine: &EngineReading,
) -> Result<ExpertOutput, String> {
    let manifest = manifest.as_ref().map_err(String::clone)?;
    let entry = piece.ok_or_else(|| {
        format!(
            "--expert: {} is not the score of a piece in {}/manifest.json",
            path.display(),
            manifest.root.display()
        )
    })?;
    load_expert(manifest, entry, engine)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn file_stem(path: &Path) -> String {
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default()
}
