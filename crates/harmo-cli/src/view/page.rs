//! Assembles the self-contained page: the viewer's code and styles, the analysis document,
//! the score outline and the score file, all inline.

use super::base64;
use super::expert::ExpertOutput;
use super::outline::ScoreOutline;
use crate::table::document::TableOutput;
use flate2::Compression;
use flate2::write::GzEncoder;
use harmo::output::analysis::AnalysisOutput;
use serde::Serialize;

const VIEWER_SCRIPT: &str = include_str!("../../../../viewer/dist/harmo-viewer.js");
const VIEWER_STYLES: &str = include_str!("../../../../viewer/dist/harmo-viewer.css");

/// The Verovio release that pages load by default. `viewer/package.json` pins the same one for the tests.
pub const VEROVIO_VERSION: &str = "6.4.1";

/// The score file as the page embeds it.
pub struct EmbeddedScore<'a> {
    pub bytes: &'a [u8],
    /// True for a compressed MusicXML file (.mxl), false for MusicXML text in UTF-8.
    pub is_compressed: bool,
}

/// The analyses that the page shows under the score.
pub struct PageAnalyses<'a> {
    pub engine: &'a AnalysisOutput,
    /// The piece's expert analyses compared with the engine's, when the page shows them.
    pub expert: Option<&'a ExpertOutput>,
    /// What became of every reading considered at each moment.
    pub table: &'a TableOutput,
}

#[derive(Serialize)]
struct Settings<'a> {
    verovio: &'a str,
}

/// Returns the address from which pages load Verovio unless `--verovio` names another.
pub fn default_verovio_url() -> String {
    format!("https://cdn.jsdelivr.net/npm/verovio@{VEROVIO_VERSION}/dist/verovio-toolkit-wasm.js")
}

pub fn render_page(
    analyses: &PageAnalyses,
    outline: &ScoreOutline,
    score: &EmbeddedScore,
    verovio: &str,
) -> Result<String, String> {
    let settings = Settings { verovio };
    Ok([
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n",
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>",
        &escape_text(&outline.title),
        "</title>\n<style>",
        VIEWER_STYLES,
        "</style>\n</head>\n<body>\n<div id=\"harmo-viewer\"></div>\n",
        "<script type=\"application/json\" id=\"harmo-analysis\">",
        &script_json(analyses.engine)?,
        "</script>\n",
        &expert_script(analyses.expert)?,
        "<script type=\"text/plain\" id=\"harmo-table\">",
        &compressed_json(analyses.table)?,
        "</script>\n",
        "<script type=\"application/json\" id=\"harmo-outline\">",
        &script_json(outline)?,
        "</script>\n<script type=\"application/json\" id=\"harmo-settings\">",
        &script_json(&settings)?,
        "</script>\n<script type=\"text/plain\" id=\"harmo-score\" data-compressed=\"",
        if score.is_compressed { "true" } else { "false" },
        "\">",
        &base64::encode(score.bytes),
        "</script>\n<script>",
        &VIEWER_SCRIPT.replace("</script", "<\\/script"),
        "</script>\n</body>\n</html>\n",
    ]
    .concat())
}

/// Returns the script element that carries the expert analyses, or nothing when the page shows none.
fn expert_script(expert: Option<&ExpertOutput>) -> Result<String, String> {
    let Some(expert) = expert else { return Ok(String::new()) };
    let json = script_json(expert)?;
    Ok(format!("<script type=\"application/json\" id=\"harmo-expert\">{json}</script>\n"))
}

/// Serializes a value as JSON, compressed with gzip and written in base64, for a document that repeats itself much.
fn compressed_json<T: Serialize>(value: &T) -> Result<String, String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    serde_json::to_writer(&mut encoder, value).map_err(|e| e.to_string())?;
    encoder.finish().map(|bytes| base64::encode(&bytes)).map_err(|e| e.to_string())
}

/// Serializes a value as compact JSON that is safe inside a script element.
fn script_json<T: Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map(|json| escape_for_script(&json)).map_err(|e| e.to_string())
}

/// Escapes JSON for a script element: "<" may not begin a closing tag or a comment there.
fn escape_for_script(json: &str) -> String {
    json.replace('<', "\\u003c")
}

fn escape_text(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_in_a_script_element_cannot_close_it() {
        assert_eq!(escape_for_script("{\"a\":\"</script>\"}"), "{\"a\":\"\\u003c/script>\"}");
    }

    #[test]
    fn the_default_verovio_release_is_the_one_the_viewer_is_tested_with() {
        let package: serde_json::Value =
            serde_json::from_str(include_str!("../../../../viewer/package.json")).unwrap();
        assert_eq!(package["devDependencies"]["verovio"], VEROVIO_VERSION);
    }
}
